/*
 * Copyright 2020 Nikolay Sivov for CodeWeavers
 *
 * This library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 2.1 of the License, or (at your option) any later version.
 *
 * This library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public
 * License along with this library; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301, USA
 */

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COBJMACROS
#include "mfapi.h"
#include "mfidl.h"
#include "mfreadwrite.h"
#include "pathcch.h"
#include "wine/mfinternal.h"
#include "mf_private.h"

#include "wine/debug.h"
#include "wine/list.h"

WINE_DEFAULT_DEBUG_CHANNEL(mfplat);

enum writer_state
{
    SINK_WRITER_STATE_INITIAL = 0,
    SINK_WRITER_STATE_WRITING,
};

struct marker_context
{
    IUnknown IUnknown_iface;
    LONG refcount;

    unsigned int marker_type;
    void *user_context;
};

struct pending_item
{
    struct list entry;
    unsigned int marker_type;
    IMFSample *sample;
    LONGLONG timestamp;
    void *user_context;
};

struct stream
{
    IMFStreamSink *stream_sink;
    IMFTransform *converter, *encoder;
    MF_SINK_WRITER_STATISTICS stats;
    BOOL type_is_default;
    LONGLONG output_offset;
    BOOL has_output_offset;
    GUID major_type, subtype;
    UINT32 frame_rate_num, frame_rate_den;
    struct list queue; /* struct pending_item. */
};

struct sink_writer
{
    IMFSinkWriterEx IMFSinkWriterEx_iface;
    IMFAsyncCallback events_callback;
    LONG refcount;

    struct
    {
        struct stream *items;
        size_t count;
        size_t capacity;
        DWORD next_id;
    } streams;

    IMFPresentationClock *clock;
    IMFMediaSink *sink;
    enum writer_state state;
    HRESULT status;
    MF_SINK_WRITER_STATISTICS stats;

    IMFAttributes *attributes;
    IMFSinkWriterCallback *callback;
    LONGLONG first_timestamp;
    BOOL has_first_timestamp;
    WCHAR *output_url;

    CRITICAL_SECTION cs;
};

static struct sink_writer *impl_from_IMFSinkWriterEx(IMFSinkWriterEx *iface)
{
    return CONTAINING_RECORD(iface, struct sink_writer, IMFSinkWriterEx_iface);
}

static struct sink_writer *impl_from_events_callback_IMFAsyncCallback(IMFAsyncCallback *iface)
{
    return CONTAINING_RECORD(iface, struct sink_writer, events_callback);
}

static struct marker_context *impl_from_marker_context_IUnknown(IUnknown *iface)
{
    return CONTAINING_RECORD(iface, struct marker_context, IUnknown_iface);
}

static HRESULT WINAPI marker_context_QueryInterface(IUnknown *iface, REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IUnknown_AddRef(iface);
        return S_OK;
    }

    *out = NULL;
    return E_NOINTERFACE;
}

static ULONG WINAPI marker_context_AddRef(IUnknown *iface)
{
    struct marker_context *context = impl_from_marker_context_IUnknown(iface);
    return InterlockedIncrement(&context->refcount);
}

static ULONG WINAPI marker_context_Release(IUnknown *iface)
{
    struct marker_context *context = impl_from_marker_context_IUnknown(iface);
    LONG refcount = InterlockedDecrement(&context->refcount);

    if (!refcount)
        free(context);

    return refcount;
}

static const IUnknownVtbl marker_context_vtbl =
{
    marker_context_QueryInterface,
    marker_context_AddRef,
    marker_context_Release,
};

static struct marker_context *unsafe_impl_from_marker_context_IUnknown(IUnknown *iface)
{
    if (!iface)
        return NULL;
    assert(iface->lpVtbl == &marker_context_vtbl);
    return CONTAINING_RECORD(iface, struct marker_context, IUnknown_iface);
}

static HRESULT create_marker_context(unsigned int marker_type, void *user_context,
        IUnknown **ret)
{
    struct marker_context *object;

    if (!(object = calloc(1, sizeof(*object))))
        return E_OUTOFMEMORY;

    object->IUnknown_iface.lpVtbl = &marker_context_vtbl;
    object->refcount = 1;
    object->marker_type = marker_type;
    object->user_context = user_context;

    *ret = &object->IUnknown_iface;

    return S_OK;
}
static void stream_release_transforms(struct stream *stream)
{
    if (stream->converter)
        IMFTransform_Release(stream->converter);
    stream->converter = NULL;

    if (stream->encoder)
        IMFTransform_Release(stream->encoder);
    stream->encoder = NULL;
}

static HRESULT stream_get_type(struct stream *stream, IMFMediaType **out_type)
{
    IMFMediaTypeHandler *type_handler;
    HRESULT hr;

    if (FAILED(hr = IMFStreamSink_GetMediaTypeHandler(stream->stream_sink, &type_handler)))
        return hr;
    hr = IMFMediaTypeHandler_GetCurrentMediaType(type_handler, out_type);

    IMFMediaTypeHandler_Release(type_handler);
    return hr;
}

static HRESULT stream_enumerate_transforms(struct stream *stream, IMFMediaType *input_type, IMFMediaType *output_type,
        BOOL use_encoder, IMFAttributes *attributes, IMFActivate ***out_activates, UINT32 *out_count)
{
    UINT32 flags = MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER;
    UINT32 disable_converter = 0, use_hardware_transforms = 0;
    MFT_REGISTER_TYPE_INFO input_type_info, output_type_info;
    GUID category;
    HRESULT hr;

    /* Check writer attributes. */
    if (attributes)
    {
        IMFAttributes_GetUINT32(attributes, &MF_READWRITE_DISABLE_CONVERTERS, &disable_converter);
        IMFAttributes_GetUINT32(attributes, &MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, &use_hardware_transforms);
        if (use_hardware_transforms)
            flags |= MFT_ENUM_FLAG_HARDWARE;
    }

    /* Neither encoder nor converter is allowed, return failure. */
    if (!use_encoder && disable_converter)
        return E_FAIL;

    /* Get type infos. */
    if (FAILED(hr = IMFMediaType_GetMajorType(input_type, &input_type_info.guidMajorType))
            || FAILED(hr = IMFMediaType_GetGUID(input_type, &MF_MT_SUBTYPE, &input_type_info.guidSubtype)))
        return hr;
    if (FAILED(hr = IMFMediaType_GetMajorType(output_type, &output_type_info.guidMajorType))
            || FAILED(hr = IMFMediaType_GetGUID(output_type, &MF_MT_SUBTYPE, &output_type_info.guidSubtype)))
        return hr;

    /* Set category according to major type. */
    if (IsEqualGUID(&output_type_info.guidMajorType, &MFMediaType_Video))
        category = use_encoder ? MFT_CATEGORY_VIDEO_ENCODER : MFT_CATEGORY_VIDEO_PROCESSOR;
    else if (IsEqualGUID(&output_type_info.guidMajorType, &MFMediaType_Audio))
        category = use_encoder ? MFT_CATEGORY_AUDIO_ENCODER : MFT_CATEGORY_AUDIO_EFFECT;
    else
        return MF_E_TOPO_CODEC_NOT_FOUND;

    /* Enumerate available transforms. */
    *out_count = 0;
    if (FAILED(hr = MFTEnumEx(category, flags,
            (disable_converter ? &input_type_info : NULL), &output_type_info, out_activates, out_count)))
        return hr;
    if (!*out_count)
        return MF_E_TOPO_CODEC_NOT_FOUND;

    return hr;
}

static HRESULT stream_set_transform(struct stream *stream, IMFTransform *transform,
        IMFMediaType *input_type, IMFMediaType *output_type, BOOL use_encoder)
{
    IMFMediaType *current_type = NULL;
    HRESULT hr;

    /* Set the output type on transform. */
    if (FAILED(hr = IMFTransform_SetOutputType(transform, 0, output_type, 0)))
    {
        if (hr != MF_E_TRANSFORM_TYPE_NOT_SET)
            return hr;
    }
    else
    {
        if (FAILED(hr = IMFTransform_GetOutputCurrentType(transform, 0, &current_type)))
            return hr;
    }

    /* Set the input type on transform. */
    if ((current_type && FAILED(hr = update_media_type(input_type, current_type, FALSE)))
            || FAILED(hr = IMFTransform_SetInputType(transform, 0, input_type, 0)))
    {
        IMFMediaType_Release(current_type);
        return hr;
    }

    /* Set the output type on transform if input type is required first (e.g. audio converter). */
    if (!current_type)
    {
        if (FAILED(hr = IMFTransform_GetInputCurrentType(transform, 0, &current_type)))
            return hr;

        if (FAILED(hr = update_media_type(output_type, current_type, FALSE))
                || FAILED(hr = IMFTransform_SetOutputType(transform, 0, output_type, 0)))
        {
            IMFMediaType_Release(current_type);
            return hr;
        }
    }

    /* Set the transform to stream. */
    if (use_encoder)
    {
        TRACE("Created encoder %p.\n", transform);
        stream->encoder = transform;
    }
    else
    {
        TRACE("Created converter %p.\n", transform);
        stream->converter = transform;
    }

    IMFMediaType_Release(current_type);
    return hr;
}

static HRESULT stream_create_transforms(struct stream *stream,
        IMFMediaType *input_type, IMFMediaType *output_type, BOOL use_encoder, IMFAttributes *attributes)
{
    IMFMediaType *encoder_input_type;
    IMFActivate **activates;
    IMFTransform *transform;
    UINT32 count = 0, i;
    HRESULT hr;

    /* Enumerate available transforms. */
    if (FAILED(hr = stream_enumerate_transforms(stream, input_type, output_type, use_encoder, attributes, &activates, &count)))
        return hr;
    for (i = 0; i < count; i++)
    {
        if (FAILED(hr = IMFActivate_ActivateObject(activates[i], &IID_IMFTransform, (void **)&transform)))
            continue;
        if (SUCCEEDED(hr = stream_set_transform(stream, transform, input_type, output_type, use_encoder)))
            break;

        /* Failed to use a single encoder, try using an encoder and a converter. */
        if (use_encoder && SUCCEEDED(hr = IMFTransform_GetInputAvailableType(transform, 0, 0, &encoder_input_type)))
        {
            /* Create the converter with a recursive call. */
            hr = stream_create_transforms(stream, input_type, encoder_input_type, FALSE, attributes);
            IMFMediaType_Release(encoder_input_type);
            if (SUCCEEDED(hr))
            {
                /* Converter is already set in the recursive call, set encoder here. */
                stream->encoder = transform;
                TRACE("Created encoder %p.", transform);
                break;
            }
        }

        IMFTransform_Release(transform);
    }

    for (i = 0; i < count; ++i)
        IMFActivate_Release(activates[i]);
    CoTaskMemFree(activates);

    return hr;
}

static struct stream *sink_writer_get_stream(const struct sink_writer *writer, DWORD index)
{
    if (index >= writer->streams.count)
        return NULL;
    return &writer->streams.items[index];
}

static void sink_writer_release_pending_item(struct pending_item *item)
{
    list_remove(&item->entry);
    if (item->sample)
        IMFSample_Release(item->sample);
    free(item);
}

static HRESULT WINAPI sink_writer_QueryInterface(IMFSinkWriterEx *iface, REFIID riid, void **out)
{
    TRACE("%p, %s, %p.\n", iface, debugstr_guid(riid), out);

    if (IsEqualIID(riid, &IID_IMFSinkWriterEx)
            || IsEqualIID(riid, &IID_IMFSinkWriter)
            || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFSinkWriterEx_AddRef(iface);
        return S_OK;
    }

    WARN("Unsupported %s.\n", debugstr_guid(riid));
    *out = NULL;
    return E_NOINTERFACE;
}

static ULONG WINAPI sink_writer_AddRef(IMFSinkWriterEx *iface)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    ULONG refcount = InterlockedIncrement(&writer->refcount);

    TRACE("%p, %lu.\n", iface, refcount);

    return refcount;
}

static void sink_writer_drop_pending_items(struct stream *stream)
{
    struct pending_item *item, *next;

    LIST_FOR_EACH_ENTRY_SAFE(item, next, &stream->queue, struct pending_item, entry)
    {
        sink_writer_release_pending_item(item);
    }
}

static ULONG WINAPI sink_writer_Release(IMFSinkWriterEx *iface)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    ULONG refcount = InterlockedDecrement(&writer->refcount);
    unsigned int i;

    TRACE("%p, %lu.\n", iface, refcount);

    if (!refcount)
    {
        if (writer->clock)
            IMFPresentationClock_Release(writer->clock);
        if (writer->sink)
            IMFMediaSink_Release(writer->sink);
        if (writer->attributes)
            IMFAttributes_Release(writer->attributes);
        if (writer->callback)
            IMFSinkWriterCallback_Release(writer->callback);
        for (i = 0; i < writer->streams.count; ++i)
        {
            struct stream *stream = &writer->streams.items[i];

            if (stream->stream_sink)
                IMFStreamSink_Release(stream->stream_sink);
            stream_release_transforms(stream);
            sink_writer_drop_pending_items(stream);
        }
        DeleteCriticalSection(&writer->cs);
        free(writer);
    }

    return refcount;
}

static HRESULT sink_writer_add_stream(struct sink_writer *writer, IMFStreamSink *stream_sink, DWORD *index)
{
    IMFMediaTypeHandler *type_handler;
    IMFMediaType *media_type;
    struct stream *stream;
    DWORD id = 0;
    HRESULT hr;

    if (!mf_array_reserve((void **)&writer->streams.items, &writer->streams.capacity, writer->streams.count + 1,
            sizeof(*writer->streams.items)))
    {
        return E_OUTOFMEMORY;
    }

    if (FAILED(hr = IMFStreamSink_GetIdentifier(stream_sink, &id))) return hr;

    *index = writer->streams.count++;

    stream = &writer->streams.items[*index];
    memset(stream, 0, sizeof(*stream));
    stream->stream_sink = stream_sink;
    IMFStreamSink_AddRef(stream_sink);
    stream->stats.cb = sizeof(stream->stats);
    list_init(&stream->queue);

    writer->streams.next_id = max(writer->streams.next_id, id);

    if (FAILED(hr = IMFStreamSink_GetMediaTypeHandler(stream_sink, &type_handler))) return hr;

    if (SUCCEEDED(hr = IMFMediaTypeHandler_GetCurrentMediaType(type_handler, &media_type)))
        IMFMediaType_Release(media_type);
    else
    {
        if (SUCCEEDED(hr = IMFMediaTypeHandler_GetMediaTypeByIndex(type_handler, 0, &media_type)))
        {
            hr = IMFMediaTypeHandler_SetCurrentMediaType(type_handler, media_type);
            IMFMediaType_Release(media_type);
        }
        stream->type_is_default = TRUE;
    }
    IMFMediaTypeHandler_Release(type_handler);

    return hr;
}

static HRESULT WINAPI sink_writer_AddStream(IMFSinkWriterEx *iface, IMFMediaType *media_type, DWORD *index)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = MF_E_INVALIDREQUEST;
    IMFStreamSink *stream_sink;
    DWORD id;

    TRACE("%p, %p, %p.\n", iface, media_type, index);

    if (!media_type)
        return E_INVALIDARG;

    if (!index)
        return E_POINTER;

    /* Patch lokal: Wine muxer cannot start an AAC stream without codec
       data. Add AudioSpecificConfig when the app did not set user data. */
    {
        GUID subtype;
        if (SUCCEEDED(IMFMediaType_GetGUID(media_type, &MF_MT_SUBTYPE, &subtype))
                && IsEqualGUID(&subtype, &MFAudioFormat_AAC)
                && FAILED(IMFMediaType_GetItem(media_type, &MF_MT_USER_DATA, NULL)))
        {
            static const UINT32 rates[] = {96000,88200,64000,48000,44100,32000,24000,22050,16000,12000,11025,8000,7350};
            UINT32 channels = 2, rate = 48000, i, index = 3;
            BYTE asc[2];
            IMFMediaType_GetUINT32(media_type, &MF_MT_AUDIO_NUM_CHANNELS, &channels);
            IMFMediaType_GetUINT32(media_type, &MF_MT_AUDIO_SAMPLES_PER_SECOND, &rate);
            for (i = 0; i < ARRAY_SIZE(rates); ++i)
                if (rates[i] == rate) index = i;
            asc[0] = (2 << 3) | (index >> 1);
            asc[1] = ((index & 1) << 7) | (channels << 3);
            IMFMediaType_SetBlob(media_type, &MF_MT_USER_DATA, asc, sizeof(asc));
        }
    }

    EnterCriticalSection(&writer->cs);

    if (writer->state == SINK_WRITER_STATE_INITIAL)
    {
        id = writer->streams.next_id + 1;
        if (SUCCEEDED(hr = IMFMediaSink_AddStreamSink(writer->sink, id, media_type, &stream_sink)))
        {
            if (FAILED(hr = sink_writer_add_stream(writer, stream_sink, index)))
                IMFMediaSink_RemoveStreamSink(writer->sink, id);
            else
            {
                struct stream *st = &writer->streams.items[*index];
                UINT64 rate = 0;
                IMFMediaType_GetGUID(media_type, &MF_MT_MAJOR_TYPE, &st->major_type);
                IMFMediaType_GetGUID(media_type, &MF_MT_SUBTYPE, &st->subtype);
                if (SUCCEEDED(IMFMediaType_GetUINT64(media_type, &MF_MT_FRAME_RATE, &rate)))
                {
                    st->frame_rate_num = (UINT32)(rate >> 32);
                    st->frame_rate_den = (UINT32)rate;
                }
            }
        }
    }

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_SetInputMediaType(IMFSinkWriterEx *iface, DWORD index, IMFMediaType *type,
        IMFAttributes *parameters)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = MF_E_INVALIDMEDIATYPE;
    IMFMediaType *stream_type = NULL;
    struct stream *stream;
    DWORD flags;

    TRACE("%p, %lu, %p, %p.\n", iface, index, type, parameters);

    if (!type)
        return E_INVALIDARG;

    EnterCriticalSection(&writer->cs);

    if (!(stream = sink_writer_get_stream(writer, index)))
    {
        hr = MF_E_INVALIDSTREAMNUMBER;
        goto done;
    }

    /* Stream media type may be set once only, if the sink supports the type. If the stream
     * sink had a type when the stream was added, that counts and type_is_default is false.
     * Subsequent type changes will add transform(s) as required. */
    if (stream->type_is_default)
    {
        IMFMediaTypeHandler *type_handler;

        if (FAILED(hr = IMFStreamSink_GetMediaTypeHandler(stream->stream_sink, &type_handler)))
            goto done;
        if (FAILED(hr = IMFMediaTypeHandler_SetCurrentMediaType(type_handler, type)))
            FIXME("Type not supported (which may not match native), inserting a transform.\n");
        IMFMediaTypeHandler_Release(type_handler);
        stream->type_is_default = FALSE;
    }

    if (FAILED(hr))
    {
        if (FAILED(hr = stream_get_type(stream, &stream_type))
                || FAILED(hr = IMFMediaType_IsEqual(type, stream_type, &flags)))
            goto done;

        if (!(flags & MF_MEDIATYPE_EQUAL_MAJOR_TYPES))
        {
            hr = MF_E_INVALIDMEDIATYPE;
            goto done;
        }

        /* Types are not compatible, create transforms. */
        stream_release_transforms(stream);
        if (!(flags & MF_MEDIATYPE_EQUAL_FORMAT_DATA))
        {
            /* Try only using converter first, then try again with encoder. */
            if (FAILED(hr = stream_create_transforms(stream, type, stream_type, FALSE, writer->attributes)))
                hr = stream_create_transforms(stream, type, stream_type, TRUE, writer->attributes);
        }
    }

done:
    if (stream_type)
        IMFMediaType_Release(stream_type);
    LeaveCriticalSection(&writer->cs);
    return hr;
}

static HRESULT sink_writer_set_presentation_clock(struct sink_writer *writer)
{
    IMFPresentationTimeSource *time_source = NULL;
    HRESULT hr;

    if (FAILED(hr = MFCreatePresentationClock(&writer->clock))) return hr;

    if (FAILED(IMFMediaSink_QueryInterface(writer->sink, &IID_IMFPresentationTimeSource, (void **)&time_source)))
        hr = MFCreateSystemTimeSource(&time_source);

    if (SUCCEEDED(hr = IMFPresentationClock_SetTimeSource(writer->clock, time_source)))
        hr = IMFMediaSink_SetPresentationClock(writer->sink, writer->clock);

    if (time_source)
        IMFPresentationTimeSource_Release(time_source);

    return hr;
}

static HRESULT WINAPI sink_writer_BeginWriting(IMFSinkWriterEx *iface)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = S_OK;
    unsigned int i;

    TRACE("%p.\n", iface);

    EnterCriticalSection(&writer->cs);

    if (!writer->streams.count)
        hr = MF_E_INVALIDREQUEST;
    else if (writer->state != SINK_WRITER_STATE_INITIAL)
        hr = MF_E_INVALIDREQUEST;
    else if (SUCCEEDED(hr = sink_writer_set_presentation_clock(writer)))
    {
        for (i = 0; i < writer->streams.count; ++i)
        {
            struct stream *stream = &writer->streams.items[i];

            if (FAILED(hr = IMFStreamSink_BeginGetEvent(stream->stream_sink, &writer->events_callback,
                    (IUnknown *)stream->stream_sink)))
            {
                WARN("Failed to subscribe to events for steam %u, hr %#lx.\n", i, hr);
            }

            if (stream->converter)
                IMFTransform_ProcessMessage(stream->converter, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            if (stream->encoder)
                IMFTransform_ProcessMessage(stream->encoder, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
        }

        if (SUCCEEDED(hr))
            hr = IMFPresentationClock_Start(writer->clock, 0);

        writer->state = SINK_WRITER_STATE_WRITING;
    }

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT sink_writer_get_buffer_length(IMFSample *sample, LONGLONG *timestamp, DWORD *length)
{
    IMFMediaBuffer *buffer;
    HRESULT hr;

    *timestamp = 0;
    *length = 0;

    if (FAILED(hr = IMFSample_ConvertToContiguousBuffer(sample, &buffer))) return hr;
    hr = IMFMediaBuffer_GetCurrentLength(buffer, length);
    IMFMediaBuffer_Release(buffer);
    if (FAILED(hr)) return hr;
    if (!*length) return E_INVALIDARG;
    IMFSample_GetSampleTime(sample, timestamp);

    return hr;
}

static HRESULT sink_writer_place_marker(struct sink_writer *writer, struct stream *stream, unsigned int marker_type,
        LONGLONG timestamp, void *user_context)
{
    PROPVARIANT value, context;
    IUnknown *context_obj;
    HRESULT hr;

    if (FAILED(hr = create_marker_context(marker_type, user_context, &context_obj))) return hr;

    context.vt = VT_UNKNOWN;
    context.punkVal = context_obj;
    value.vt = VT_I8;
    value.hVal.QuadPart = timestamp;
    hr = IMFStreamSink_PlaceMarker(stream->stream_sink, marker_type, marker_type == MFSTREAMSINK_MARKER_TICK ? &value : NULL,
            &context);
    IUnknown_Release(context_obj);
    return hr;
}

static HRESULT sink_writer_queue_marker(struct sink_writer *writer, struct stream *stream, unsigned int marker_type,
        LONGLONG timestamp, void *user_context)
{
    struct pending_item *item;

    if (list_empty(&stream->queue))
        return sink_writer_place_marker(writer, stream, marker_type, timestamp, user_context);

    if (!(item = calloc(1, sizeof(*item))))
        return E_OUTOFMEMORY;

    item->marker_type = marker_type;
    item->timestamp = timestamp;
    list_add_tail(&stream->queue, &item->entry);

    return S_OK;
}

static HRESULT sink_writer_send_stream_tick(struct sink_writer *writer, unsigned int index, LONGLONG timestamp)
{
    struct stream *stream;

    if (!(stream = sink_writer_get_stream(writer, index))) return MF_E_INVALIDSTREAMNUMBER;

    writer->stats.llLastStreamTickReceived = timestamp;
    writer->stats.qwNumStreamTicksReceived++;
    stream->stats.llLastStreamTickReceived = timestamp;
    stream->stats.qwNumStreamTicksReceived++;

    return sink_writer_queue_marker(writer, stream, MFSTREAMSINK_MARKER_TICK, timestamp, NULL);
}

static HRESULT sink_writer_notify_end_of_segment(struct sink_writer *writer, unsigned int index)
{
    struct stream *stream;

    if (!(stream = sink_writer_get_stream(writer, index))) return MF_E_INVALIDSTREAMNUMBER;

    return sink_writer_queue_marker(writer, stream, MFSTREAMSINK_MARKER_ENDOFSEGMENT, 0, NULL);
}

static HRESULT sink_writer_flush(struct sink_writer *writer, unsigned int index)
{
    struct stream *stream;

    if (!(stream = sink_writer_get_stream(writer, index))) return MF_E_INVALIDSTREAMNUMBER;

    sink_writer_drop_pending_items(stream);

    IMFStreamSink_Flush(stream->stream_sink);

    if (stream->converter)
        IMFTransform_ProcessMessage(stream->converter, MFT_MESSAGE_COMMAND_FLUSH, 0);
    if (stream->encoder)
        IMFTransform_ProcessMessage(stream->encoder, MFT_MESSAGE_COMMAND_FLUSH, 0);

    return sink_writer_place_marker(writer, stream, MFSTREAMSINK_MARKER_ENDOFSEGMENT, 0, NULL);
}

static HRESULT sink_writer_process_sample(struct sink_writer *writer, struct stream *stream)
{
    struct pending_item *item, *next;
    LONGLONG timestamp;
    IMFSample *sample;
    HRESULT hr;

    if (list_empty(&stream->queue)) return S_OK;
    item = LIST_ENTRY(list_head(&stream->queue), struct pending_item, entry);
    if (!item->sample) return S_OK;

    IMFSample_AddRef((sample = item->sample));
    sink_writer_release_pending_item(item);

    writer->stats.dwNumOutstandingSinkSampleRequests--;
    stream->stats.dwNumOutstandingSinkSampleRequests--;

    if (FAILED(hr = IMFSample_GetSampleTime(sample, &timestamp)))
    {
        IMFSample_Release(sample);
        writer->status = hr;
        return S_OK;
    }

    writer->stats.llLastTimestampProcessed = timestamp;
    stream->stats.llLastTimestampProcessed = timestamp;

    hr = IMFStreamSink_ProcessSample(stream->stream_sink, sample);
    IMFSample_Release(sample);
    if (FAILED(hr)) return hr;

    LIST_FOR_EACH_ENTRY_SAFE(item, next, &stream->queue, struct pending_item, entry)
    {
        if (item->sample) break;
        sink_writer_place_marker(writer, stream, item->marker_type, item->timestamp, item->user_context);
        sink_writer_release_pending_item(item);
    }

    return hr;
}

/* --- Patch lokal Flint 30 Des 2026: encode pipeline + Finalize.
   Upstream Wine 12.0-rc2: sink_writer_encode_sample queues the raw sample
   (FIXME call the encoder) and sink_writer_Finalize returns E_NOTIMPL.
   This patch feeds converter/encoder transforms, queues their output,
   drains on Finalize, then finalizes the media sink. --- */
static HRESULT sink_writer_queue_sample(struct stream *stream, IMFSample *sample)
{
    struct pending_item *item;
    LONGLONG sample_time;
    /* Patch lokal: Wine video encoder adds a huge constant to output
       timestamps (observed 36000000000000). Subtract the first output
       timestamp so the muxer writes sane ctts values. */
    if (SUCCEEDED(IMFSample_GetSampleTime(sample, &sample_time)))
    {
        if (!stream->has_output_offset)
        {
            stream->output_offset = sample_time;
            stream->has_output_offset = TRUE;
        }
        IMFSample_SetSampleTime(sample, sample_time - stream->output_offset);
    }
    if (!(item = calloc(1, sizeof(*item))))
        return E_OUTOFMEMORY;
    item->sample = sample;
    IMFSample_AddRef(item->sample);
    list_add_tail(&stream->queue, &item->entry);
    return S_OK;
}

static HRESULT sink_writer_transform_drain(struct sink_writer *writer, struct stream *stream,
        IMFTransform *transform, IMFTransform *next);

static HRESULT sink_writer_transform_feed(struct sink_writer *writer, struct stream *stream,
        IMFTransform *transform, IMFTransform *next, IMFSample *sample)
{
    HRESULT hr;
    while ((hr = IMFTransform_ProcessInput(transform, 0, sample, 0)) == MF_E_NOTACCEPTING)
    {
        if (FAILED(hr = sink_writer_transform_drain(writer, stream, transform, next)))
            return hr;
    }
    if (FAILED(hr))
        return hr;
    return sink_writer_transform_drain(writer, stream, transform, next);
}

static HRESULT sink_writer_transform_drain(struct sink_writer *writer, struct stream *stream,
        IMFTransform *transform, IMFTransform *next)
{
    MFT_OUTPUT_STREAM_INFO info;
    DWORD size = 1024 * 1024;
    HRESULT hr = S_OK;
    unsigned int guard;

    if (SUCCEEDED(IMFTransform_GetOutputStreamInfo(transform, 0, &info)) && info.cbSize)
        size = info.cbSize;

    for (guard = 0; guard < 10000; ++guard)
    {
        MFT_OUTPUT_DATA_BUFFER output;
        IMFMediaBuffer *buffer;
        IMFSample *sample;
        DWORD status = 0;

        if (FAILED(hr = MFCreateSample(&sample)))
            return hr;
        if (FAILED(hr = MFCreateMemoryBuffer(size, &buffer)))
        {
            IMFSample_Release(sample);
            return hr;
        }
        IMFSample_AddBuffer(sample, buffer);
        IMFMediaBuffer_Release(buffer);

        memset(&output, 0, sizeof(output));
        output.pSample = sample;
        hr = IMFTransform_ProcessOutput(transform, 0, 1, &output, &status);
        if (output.pEvents)
            IMFCollection_Release(output.pEvents);
        if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT)
        {
            IMFSample_Release(sample);
            return S_OK;
        }
        if (hr == MF_E_TRANSFORM_STREAM_CHANGE)
        {
            IMFMediaType *type;
            IMFSample_Release(sample);
            if (SUCCEEDED(IMFTransform_GetOutputAvailableType(transform, 0, 0, &type)))
            {
                IMFTransform_SetOutputType(transform, 0, type, 0);
                IMFMediaType_Release(type);
                continue;
            }
            return hr;
        }
        if (FAILED(hr))
        {
            IMFSample_Release(sample);
            return hr;
        }
        if (next)
            hr = sink_writer_transform_feed(writer, stream, next, NULL, sample);
        else
            hr = sink_writer_queue_sample(stream, sample);
        IMFSample_Release(sample);
        if (FAILED(hr))
            return hr;
    }
    return S_OK;
}

static HRESULT sink_writer_encode_sample(struct sink_writer *writer, struct stream *stream, IMFSample *sample)
{
    if (stream->converter && stream->encoder)
        return sink_writer_transform_feed(writer, stream, stream->converter, stream->encoder, sample);
    if (stream->encoder)
        return sink_writer_transform_feed(writer, stream, stream->encoder, NULL, sample);
    if (stream->converter)
        return sink_writer_transform_feed(writer, stream, stream->converter, NULL, sample);
    return sink_writer_queue_sample(stream, sample);
}

static HRESULT sink_writer_write_sample(struct sink_writer *writer, struct stream *stream, IMFSample *sample)
{
    LONGLONG timestamp;
    DWORD length;
    HRESULT hr;

    if (FAILED(hr = sink_writer_get_buffer_length(sample, &timestamp, &length))) return hr;

    stream->stats.llLastTimestampReceived = timestamp;
    stream->stats.qwNumSamplesReceived++;
    stream->stats.dwByteCountQueued += length;

    writer->stats.llLastTimestampReceived = timestamp;
    writer->stats.qwNumSamplesReceived++;
    writer->stats.dwByteCountQueued += length;

    /* Patch lokal: normalize timestamps to the first sample. Luke Capture
       stamps frames with system time; the Wine muxer writes those absolute
       values into ctts and corrupts the MP4. Restore after encoding. */
    {
        LONGLONG sample_time;
        if (SUCCEEDED(IMFSample_GetSampleTime(sample, &sample_time)))
        {
            if (!writer->has_first_timestamp)
            {
                writer->first_timestamp = sample_time;
                writer->has_first_timestamp = TRUE;
            }
            IMFSample_SetSampleTime(sample, sample_time - writer->first_timestamp);
            hr = sink_writer_encode_sample(writer, stream, sample);
            IMFSample_SetSampleTime(sample, sample_time);
            if (FAILED(hr)) return hr;
        }
        else if (FAILED(hr = sink_writer_encode_sample(writer, stream, sample))) return hr;
    }

    if (stream->stats.dwNumOutstandingSinkSampleRequests)
        hr = sink_writer_process_sample(writer, stream);

    return hr;
}

static HRESULT WINAPI sink_writer_WriteSample(IMFSinkWriterEx *iface, DWORD index, IMFSample *sample)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    struct stream *stream;
    LONGLONG timestamp;
    DWORD length;
    HRESULT hr;

    TRACE("%p, %lu, %p.\n", iface, index, sample);

    if (!sample)
        return E_INVALIDARG;

    EnterCriticalSection(&writer->cs);

    if (writer->state != SINK_WRITER_STATE_WRITING)
        hr = MF_E_INVALIDREQUEST;
    else if (!(stream = sink_writer_get_stream(writer, index)))
    {
        hr = MF_E_INVALIDSTREAMNUMBER;
    }
    else if (SUCCEEDED(hr = sink_writer_get_buffer_length(sample, &timestamp, &length)))
    {
        stream->stats.llLastTimestampReceived = timestamp;
        stream->stats.qwNumSamplesReceived++;
        stream->stats.dwByteCountQueued += length;

        writer->stats.llLastTimestampReceived = timestamp;
        writer->stats.qwNumSamplesReceived++;
        writer->stats.dwByteCountQueued += length;

        hr = sink_writer_write_sample(writer, stream, sample);
    }

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_SendStreamTick(IMFSinkWriterEx *iface, DWORD index, LONGLONG timestamp)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr;

    TRACE("%p, %lu, %s.\n", iface, index, wine_dbgstr_longlong(timestamp));

    EnterCriticalSection(&writer->cs);

    if (writer->state != SINK_WRITER_STATE_WRITING)
        hr = MF_E_INVALIDREQUEST;
    else
        hr = sink_writer_send_stream_tick(writer, index, timestamp);

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_PlaceMarker(IMFSinkWriterEx *iface, DWORD index, void *user_context)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    struct stream *stream;
    HRESULT hr;

    TRACE("%p, %lu, %p.\n", iface, index, user_context);

    EnterCriticalSection(&writer->cs);

    if (!writer->callback)
        hr = MF_E_INVALIDREQUEST;
    else if (writer->state != SINK_WRITER_STATE_WRITING)
        hr = MF_E_INVALIDREQUEST;
    else if (!(stream = sink_writer_get_stream(writer, index)))
        hr = MF_E_INVALIDSTREAMNUMBER;
    else
        hr = sink_writer_queue_marker(writer, stream, MFSTREAMSINK_MARKER_DEFAULT, 0, user_context);

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_NotifyEndOfSegment(IMFSinkWriterEx *iface, DWORD index)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = S_OK;
    unsigned int i;

    TRACE("%p, %lu.\n", iface, index);

    EnterCriticalSection(&writer->cs);

    if (writer->state != SINK_WRITER_STATE_WRITING)
    {
        hr = MF_E_INVALIDREQUEST;
    }
    else if (index == MF_SINK_WRITER_ALL_STREAMS)
    {
        for (i = 0; i < writer->streams.count; ++i)
        {
            if (FAILED(hr = sink_writer_notify_end_of_segment(writer, i)))
            {
                WARN("Failed to place a marker for stream %u.\n", i);
                break;
            }
        }
    }
    else
    {
        hr = sink_writer_notify_end_of_segment(writer, index);
    }

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_Flush(IMFSinkWriterEx *iface, DWORD index)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = S_OK;
    unsigned int i;

    TRACE("%p, %lu.\n", iface, index);

    EnterCriticalSection(&writer->cs);

    if (writer->state != SINK_WRITER_STATE_WRITING)
        hr = MF_E_INVALIDREQUEST;
    else if (index == MF_SINK_WRITER_ALL_STREAMS)
    {
        for (i = 0; i < writer->streams.count; ++i)
        {
            if (FAILED(hr = sink_writer_flush(writer, i)))
            {
                WARN("Failed to flush stream %u.\n", i);
                break;
            }
        }
    }
    else
        hr = sink_writer_flush(writer, index);

    LeaveCriticalSection(&writer->cs);

    return hr;
}

struct finalize_callback
{
    IMFAsyncCallback IMFAsyncCallback_iface;
    LONG refcount;
    HANDLE event;
};

static struct finalize_callback *impl_from_finalize_callback(IMFAsyncCallback *iface)
{
    return CONTAINING_RECORD(iface, struct finalize_callback, IMFAsyncCallback_iface);
}

static HRESULT WINAPI finalize_callback_QueryInterface(IMFAsyncCallback *iface, REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IMFAsyncCallback) || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFAsyncCallback_AddRef(iface);
        return S_OK;
    }
    *out = NULL;
    return E_NOINTERFACE;
}

static ULONG WINAPI finalize_callback_AddRef(IMFAsyncCallback *iface)
{
    return InterlockedIncrement(&impl_from_finalize_callback(iface)->refcount);
}

static ULONG WINAPI finalize_callback_Release(IMFAsyncCallback *iface)
{
    struct finalize_callback *cb = impl_from_finalize_callback(iface);
    ULONG refcount = InterlockedDecrement(&cb->refcount);
    if (!refcount)
    {
        CloseHandle(cb->event);
        free(cb);
    }
    return refcount;
}

static HRESULT WINAPI finalize_callback_GetParameters(IMFAsyncCallback *iface, DWORD *flags, DWORD *queue)
{
    return E_NOTIMPL;
}

static HRESULT WINAPI finalize_callback_Invoke(IMFAsyncCallback *iface, IMFAsyncResult *result)
{
    SetEvent(impl_from_finalize_callback(iface)->event);
    return S_OK;
}

static const IMFAsyncCallbackVtbl finalize_callback_vtbl =
{
    finalize_callback_QueryInterface,
    finalize_callback_AddRef,
    finalize_callback_Release,
    finalize_callback_GetParameters,
    finalize_callback_Invoke,
};

/* --- Patch lokal Flint 31 Des 2026: mux deterministik lewat ffmpeg.exe.
   Media sink Wine (winegstreamer mp4mux) finalize tidak konsisten untuk
   audio plus video: BeginFinalize bisa macet walau sampel sudah diantre.
   Sampel terenkode di antrean adalah H.264 Annex B dan AAC ADTS mentah.
   Tulis ke berkas sementara, mux dengan ffmpeg.exe resmi di samping
   aplikasi, lalu ganti berkas keluaran. Gagal di titik mana pun kembali
   ke jalur media sink lama. Antrean tidak dikosongkan sebelum sukses. --- */
static BOOL sink_writer_write_queue_file(struct stream *stream, const WCHAR *path,
        LONGLONG *first_time, LONGLONG *last_end, unsigned int *count)
{
    struct pending_item *item;
    HANDLE file;
    BOOL ok = TRUE;

    *first_time = -1;
    *last_end = 0;
    *count = 0;
    file = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE)
        return FALSE;
    LIST_FOR_EACH_ENTRY(item, &stream->queue, struct pending_item, entry)
    {
        IMFMediaBuffer *buffer;
        BYTE *data;
        DWORD len, written;
        LONGLONG time = 0, duration = 0;

        if (!item->sample)
            continue;
        if (FAILED(IMFSample_ConvertToContiguousBuffer(item->sample, &buffer)))
        {
            ok = FALSE;
            break;
        }
        if (FAILED(IMFMediaBuffer_Lock(buffer, &data, NULL, &len))
                || !WriteFile(file, data, len, &written, NULL) || written != len)
            ok = FALSE;
        IMFMediaBuffer_Unlock(buffer);
        IMFMediaBuffer_Release(buffer);
        if (!ok)
            break;
        IMFSample_GetSampleTime(item->sample, &time);
        IMFSample_GetSampleDuration(item->sample, &duration);
        if (*first_time < 0)
            *first_time = time;
        if (time + duration > *last_end)
            *last_end = time + duration;
        (*count)++;
    }
    CloseHandle(file);
    return ok && *count > 0;
}

static HRESULT sink_writer_finalize_ffmpeg_mux(struct sink_writer *writer)
{
    WCHAR exe_path[MAX_PATH], ffmpeg_path[MAX_PATH], temp_dir[MAX_PATH];
    WCHAR stream_path[2][MAX_PATH], tmp_out[MAX_PATH];
    WCHAR cmd[4096];
    struct stream *video = NULL, *audio = NULL;
    LONGLONG v_first = 0, v_end = 0, a_first = 0, a_end = 0;
    unsigned int v_count = 0, a_count = 0, i;
    double fps = 30.0, audio_offset = 0.0;
    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    DWORD exit_code = 1;
    const WCHAR *ext;
    HRESULT hr = E_FAIL;

    if (!writer->output_url || writer->streams.count < 1 || writer->streams.count > 2)
        return E_FAIL;
    ext = wcsrchr(writer->output_url, L'.');
    if (!ext || wcsicmp(ext, L".mp4"))
        return E_FAIL;

    for (i = 0; i < writer->streams.count; ++i)
    {
        struct stream *stream = &writer->streams.items[i];
        if (IsEqualGUID(&stream->subtype, &MFVideoFormat_H264) && !video)
            video = stream;
        else if (IsEqualGUID(&stream->subtype, &MFAudioFormat_AAC) && !audio)
            audio = stream;
        else
            return E_FAIL;
    }
    if (!video && !audio)
        return E_FAIL;

    if (!GetModuleFileNameW(NULL, exe_path, MAX_PATH))
        return E_FAIL;
    {
        WCHAR *slash = wcsrchr(exe_path, L'\\');
        if (!slash)
            return E_FAIL;
        slash[1] = 0;
    }
    swprintf(ffmpeg_path, MAX_PATH, L"%lsffmpeg.exe", exe_path);
    if (GetFileAttributesW(ffmpeg_path) == INVALID_FILE_ATTRIBUTES)
        return E_FAIL;
    if (!GetTempPathW(MAX_PATH, temp_dir))
        return E_FAIL;

    stream_path[0][0] = stream_path[1][0] = 0;
    if (video)
    {
        if (!GetTempFileNameW(temp_dir, L"lcv", 0, stream_path[0])
                || !sink_writer_write_queue_file(video, stream_path[0], &v_first, &v_end, &v_count))
            goto done;
        if (v_count > 1 && v_end > v_first)
            fps = (double)v_count * 10000000.0 / (double)(v_end - v_first);
        else if (video->frame_rate_num && video->frame_rate_den)
            fps = (double)video->frame_rate_num / (double)video->frame_rate_den;
        if (fps < 1.0 || fps > 240.0)
            fps = 30.0;
    }
    if (audio)
    {
        if (!GetTempFileNameW(temp_dir, L"lca", 0, stream_path[1])
                || !sink_writer_write_queue_file(audio, stream_path[1], &a_first, &a_end, &a_count))
            goto done;
        if (video && a_first > v_first)
            audio_offset = (double)(a_first - v_first) / 10000000.0;
    }

    swprintf(tmp_out, MAX_PATH, L"%ls.lctmp.mp4", writer->output_url);
    if (video && audio)
        swprintf(cmd, ARRAY_SIZE(cmd),
                L"\"%ls\" -hide_banner -loglevel error -y -r %.3f -i \"%ls\" -itsoffset %.3f -i \"%ls\" "
                L"-map 0:v:0 -map 1:a:0 -c copy -movflags +faststart \"%ls\"",
                ffmpeg_path, fps, stream_path[0], audio_offset, stream_path[1], tmp_out);
    else if (video)
        swprintf(cmd, ARRAY_SIZE(cmd),
                L"\"%ls\" -hide_banner -loglevel error -y -r %.3f -i \"%ls\" "
                L"-map 0:v:0 -c copy -movflags +faststart \"%ls\"",
                ffmpeg_path, fps, stream_path[0], tmp_out);
    else
        swprintf(cmd, ARRAY_SIZE(cmd),
                L"\"%ls\" -hide_banner -loglevel error -y -i \"%ls\" "
                L"-map 0:a:0 -c copy -movflags +faststart \"%ls\"",
                ffmpeg_path, stream_path[1], tmp_out);

    memset(&si, 0, sizeof(si));
    si.cb = sizeof(si);
    if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, NULL, &si, &pi))
    {
        WARN("ffmpeg mux CreateProcess failed %lu.\n", GetLastError());
        goto done;
    }
    WaitForSingleObject(pi.hProcess, 60000);
    GetExitCodeProcess(pi.hProcess, &exit_code);
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    if (exit_code != 0)
    {
        WARN("ffmpeg mux exit %lu.\n", exit_code);
        DeleteFileW(tmp_out);
        goto done;
    }
    {
        WIN32_FILE_ATTRIBUTE_DATA data;
        if (!GetFileAttributesExW(tmp_out, GetFileExInfoStandard, &data)
                || (data.nFileSizeHigh == 0 && data.nFileSizeLow == 0))
        {
            DeleteFileW(tmp_out);
            goto done;
        }
    }
    if (!MoveFileExW(tmp_out, writer->output_url, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH))
    {
        /* Berkas keluaran masih dipegang media sink. Salin isi sebagai ganti. */
        if (!CopyFileW(tmp_out, writer->output_url, FALSE))
        {
            WARN("ffmpeg mux replace failed %lu.\n", GetLastError());
            DeleteFileW(tmp_out);
            goto done;
        }
        DeleteFileW(tmp_out);
    }
    WARN("Finalize ffmpeg mux ok fps=%.3f video=%u audio=%u.\n", fps, v_count, a_count);
    hr = S_OK;

done:
    if (stream_path[0][0])
        DeleteFileW(stream_path[0]);
    if (stream_path[1][0])
        DeleteFileW(stream_path[1]);
    return hr;
}

static HRESULT WINAPI sink_writer_Finalize(IMFSinkWriterEx *iface)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    IMFFinalizableMediaSink *finalizable = NULL;
    struct finalize_callback *cb;
    HRESULT hr = S_OK;
    unsigned int i;

    EnterCriticalSection(&writer->cs);

    if (writer->state != SINK_WRITER_STATE_WRITING)
    {
        LeaveCriticalSection(&writer->cs);
        return MF_E_INVALIDREQUEST;
    }

    WARN("Finalize start streams=%u.\n", writer->streams.count);
    /* Drain transforms so encoded tail samples reach the queue. */
    for (i = 0; i < writer->streams.count; ++i)
    {
        struct stream *stream = &writer->streams.items[i];
        if (stream->converter)
        {
            IMFTransform_ProcessMessage(stream->converter, MFT_MESSAGE_COMMAND_DRAIN, 0);
            sink_writer_transform_drain(writer, stream, stream->converter, stream->encoder);
        }
        if (stream->encoder)
        {
            IMFTransform_ProcessMessage(stream->encoder, MFT_MESSAGE_COMMAND_DRAIN, 0);
            sink_writer_transform_drain(writer, stream, stream->encoder, NULL);
        }
    }

    WARN("Finalize drained.\n");
    if (!writer->output_url)
        goto sink_path;
    {
        const WCHAR *ext = wcsrchr(writer->output_url, L'.');
        if (!ext || wcsicmp(ext, L".mp4"))
            goto sink_path;
        for (i = 0; i < writer->streams.count; ++i)
        {
            struct stream *stream = &writer->streams.items[i];
            if (!IsEqualGUID(&stream->subtype, &MFVideoFormat_H264)
                    && !IsEqualGUID(&stream->subtype, &MFAudioFormat_AAC))
                goto sink_path;
        }
    }
    /* Lepas media sink dulu supaya handle berkas keluaran benar-benar
       tertutup sebelum mux mengganti berkas dan aplikasi membukanya lagi. */
    if (writer->clock)
        IMFPresentationClock_Stop(writer->clock);
    if (writer->sink)
        IMFMediaSink_Shutdown(writer->sink);
    for (i = 0; i < writer->streams.count; ++i)
    {
        struct stream *stream = &writer->streams.items[i];
        if (stream->stream_sink)
            IMFStreamSink_Release(stream->stream_sink);
        stream->stream_sink = NULL;
    }
    if (writer->sink)
        IMFMediaSink_Release(writer->sink);
    writer->sink = NULL;
    if (writer->clock)
        IMFPresentationClock_Release(writer->clock);
    writer->clock = NULL;
    hr = sink_writer_finalize_ffmpeg_mux(writer);
    if (SUCCEEDED(hr))
    {
        /* Antrean sudah termux ke berkas keluaran. Kosongkan antrean dan
           lewati media sink Wine yang finalize-nya tidak konsisten. */
        for (i = 0; i < writer->streams.count; ++i)
        {
            struct stream *stream = &writer->streams.items[i];
            struct pending_item *item, *next;
            LIST_FOR_EACH_ENTRY_SAFE(item, next, &stream->queue, struct pending_item, entry)
                sink_writer_release_pending_item(item);
        }
        goto release_sink;
    }
    /* Mux gagal sesudah sink dilepas: tidak ada jalur sink lagi. */
    goto release_sink;
sink_path:
    hr = S_OK;
    Sleep(500); /* let async media sink start settle */
    /* Push queued samples interleaved by timestamp. Pushing one stream
       fully first can block the muxer aggregator waiting for the other. */
    for (;;)
    {
        struct stream *best_stream = NULL;
        LONGLONG best_time = 0;
        for (i = 0; i < writer->streams.count; ++i)
        {
            struct stream *stream = &writer->streams.items[i];
            struct pending_item *item;
            LONGLONG time = 0;
            if (list_empty(&stream->queue))
                continue;
            item = LIST_ENTRY(list_head(&stream->queue), struct pending_item, entry);
            if (!item->sample)
            {
                sink_writer_release_pending_item(item);
                continue;
            }
            IMFSample_GetSampleTime(item->sample, &time);
            if (!best_stream || time < best_time)
            {
                best_stream = stream;
                best_time = time;
            }
        }
        if (!best_stream)
            break;
        {
            struct pending_item *item = LIST_ENTRY(list_head(&best_stream->queue), struct pending_item, entry);
            IMFSample *sample = item->sample;
            IMFSample_AddRef(sample);
            sink_writer_release_pending_item(item);
            hr = IMFStreamSink_ProcessSample(best_stream->stream_sink, sample);
            IMFSample_Release(sample);
            if (FAILED(hr))
                WARN("ProcessSample on finalize failed %#lx.\n", hr);
        }
    }

    WARN("Finalize pushed queue.\n");
    /* clock stop removed: it queued ASYNC_STOP ahead of finalize */

    hr = IMFMediaSink_QueryInterface(writer->sink, &IID_IMFFinalizableMediaSink, (void **)&finalizable);
    if (SUCCEEDED(hr))
    {
        if (!(cb = calloc(1, sizeof(*cb))))
        {
            IMFFinalizableMediaSink_Release(finalizable);
            LeaveCriticalSection(&writer->cs);
            return E_OUTOFMEMORY;
        }
        cb->IMFAsyncCallback_iface.lpVtbl = &finalize_callback_vtbl;
        cb->refcount = 1;
        cb->event = CreateEventW(NULL, TRUE, FALSE, NULL);

        /* Media sink work items are serialized by its critical section, but
           the standard queue is multithreaded. Give queued ProcessSample
           items a short head start so finalize does not overtake them. */
        Sleep(200);

        WARN("Finalize BeginFinalize.\n");
        /* Release writer lock while finalizing: stream sink event
           callbacks need it, and the media sink may wait for them. */
        LeaveCriticalSection(&writer->cs);
        hr = IMFFinalizableMediaSink_BeginFinalize(finalizable, &cb->IMFAsyncCallback_iface, NULL);
        WARN("Finalize BeginFinalize hr=%#lx.\n", hr);
        if (SUCCEEDED(hr))
        {
            DWORD wait = WaitForSingleObject(cb->event, 30000);
            if (wait != WAIT_OBJECT_0)
                hr = HRESULT_FROM_WIN32(wait == WAIT_TIMEOUT ? ERROR_TIMEOUT : GetLastError());
        }
        EnterCriticalSection(&writer->cs);
        IMFAsyncCallback_Release(&cb->IMFAsyncCallback_iface);
        if (SUCCEEDED(hr))
            IMFFinalizableMediaSink_Shutdown(finalizable);
        IMFFinalizableMediaSink_Release(finalizable);
    }

release_sink:
    /* Release sink references so the output file handle really closes.
       Wine bytestream Close alone leaves the handle open while the sink
       object lives, and the app then fails to reopen its own file. */
    for (i = 0; i < writer->streams.count; ++i)
    {
        struct stream *stream = &writer->streams.items[i];
        if (stream->stream_sink)
            IMFStreamSink_Release(stream->stream_sink);
        stream->stream_sink = NULL;
    }
    if (writer->sink)
        IMFMediaSink_Release(writer->sink);
    writer->sink = NULL;
    if (writer->clock)
        IMFPresentationClock_Release(writer->clock);
    writer->clock = NULL;
    for (i = 0; i < writer->streams.count; ++i)
        stream_release_transforms(&writer->streams.items[i]);

    writer->state = SINK_WRITER_STATE_INITIAL;
    LeaveCriticalSection(&writer->cs);
    return hr;
}

static HRESULT sink_writer_get_service(void *object, REFGUID service, REFIID riid, void **ret)
{
    IUnknown *iface = object;
    IMFGetService *gs;
    HRESULT hr;

    if (!iface) return MF_E_UNSUPPORTED_SERVICE;

    if (IsEqualGUID(service, &GUID_NULL))
        return IUnknown_QueryInterface(iface, riid, ret);

    if (FAILED(hr = IUnknown_QueryInterface(iface, &IID_IMFGetService, (void **)&gs)))
        return hr;

    hr = IMFGetService_GetService(gs, service, riid, ret);
    IMFGetService_Release(gs);
    return hr;
}

static HRESULT WINAPI sink_writer_GetServiceForStream(IMFSinkWriterEx *iface, DWORD index, REFGUID service,
        REFIID riid, void **object)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    HRESULT hr = E_UNEXPECTED;
    struct stream *stream;

    TRACE("%p, %lu, %s, %s, %p.\n", iface, index, debugstr_guid(service), debugstr_guid(riid), object);

    EnterCriticalSection(&writer->cs);

    if (index == MF_SINK_WRITER_MEDIASINK)
        hr = sink_writer_get_service(writer->sink, service, riid, object);
    else if ((stream = sink_writer_get_stream(writer, index)))
    {
        if (stream->encoder)
            hr = sink_writer_get_service(stream->encoder, service, riid, object);
        else if (stream->converter)
            hr = sink_writer_get_service(stream->converter, service, riid, object);

        if (FAILED(hr))
            hr = sink_writer_get_service(stream->stream_sink, service, riid, object);
    }
    else
        hr = MF_E_INVALIDSTREAMNUMBER;

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_GetStatistics(IMFSinkWriterEx *iface, DWORD index, MF_SINK_WRITER_STATISTICS *stats)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    struct stream *stream;
    HRESULT hr = S_OK;

    TRACE("%p, %lu, %p.\n", iface, index, stats);

    if (!stats)
        return E_POINTER;

    if (stats->cb != sizeof(*stats))
        return E_INVALIDARG;

    EnterCriticalSection(&writer->cs);

    if (FAILED(writer->status))
        hr = writer->status;
    else if (index == MF_SINK_WRITER_ALL_STREAMS)
        *stats = writer->stats;
    else if ((stream = sink_writer_get_stream(writer, index)))
        *stats = stream->stats;
    else
        hr = MF_E_INVALIDSTREAMNUMBER;

    LeaveCriticalSection(&writer->cs);

    return hr;
}

static HRESULT WINAPI sink_writer_GetTransformForStream(IMFSinkWriterEx *iface,
        DWORD stream_index, DWORD transform_index, GUID *out_category, IMFTransform **out_transform)
{
    struct sink_writer *writer = impl_from_IMFSinkWriterEx(iface);
    GUID major_type = {}, category = {};
    IMFTransform *transform = NULL;
    IMFMediaType *stream_type;
    struct stream *stream;
    BOOL is_audio;
    HRESULT hr;

    TRACE("%p, %#lx, %#lx, %p, %p.\n", iface, stream_index, transform_index, out_category, out_transform);

    if (!out_transform)
        return E_POINTER;
    *out_transform = NULL;

    EnterCriticalSection(&writer->cs);

    if (!(stream = sink_writer_get_stream(writer, stream_index)))
    {
        LeaveCriticalSection(&writer->cs);
        return MF_E_INVALIDSTREAMNUMBER;
    }

    if (FAILED(hr = stream_get_type(stream, &stream_type)))
        goto done;
    hr = IMFMediaType_GetMajorType(stream_type, &major_type);
    IMFMediaType_Release(stream_type);

    if (FAILED(hr))
        goto done;

    is_audio = IsEqualGUID(&major_type, &MFMediaType_Audio);
    if (stream->converter && transform_index == 0)
    {
        transform = stream->converter;
        category = is_audio ? MFT_CATEGORY_AUDIO_EFFECT : MFT_CATEGORY_VIDEO_PROCESSOR;
    }
    else if ((stream->converter && transform_index == 1)
            || (!stream->converter && transform_index == 0))
    {
        transform = stream->encoder;
        category = is_audio ? MFT_CATEGORY_AUDIO_ENCODER : MFT_CATEGORY_VIDEO_ENCODER;
    }

    hr = MF_E_INVALIDINDEX;
    if (transform)
    {
        IMFTransform_AddRef((*out_transform = transform));
        if (out_category)
            *out_category = category;
        hr = S_OK;
    }

done:
    LeaveCriticalSection(&writer->cs);
    return hr;
}

static const IMFSinkWriterExVtbl sink_writer_vtbl =
{
    sink_writer_QueryInterface,
    sink_writer_AddRef,
    sink_writer_Release,
    sink_writer_AddStream,
    sink_writer_SetInputMediaType,
    sink_writer_BeginWriting,
    sink_writer_WriteSample,
    sink_writer_SendStreamTick,
    sink_writer_PlaceMarker,
    sink_writer_NotifyEndOfSegment,
    sink_writer_Flush,
    sink_writer_Finalize,
    sink_writer_GetServiceForStream,
    sink_writer_GetStatistics,
    sink_writer_GetTransformForStream,
};

static HRESULT WINAPI sink_writer_callback_QueryInterface(IMFAsyncCallback *iface,
        REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IMFAsyncCallback) ||
            IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFAsyncCallback_AddRef(iface);
        return S_OK;
    }

    WARN("Unsupported %s.\n", debugstr_guid(riid));
    *out = NULL;
    return E_NOINTERFACE;
}

static ULONG WINAPI sink_writer_events_callback_AddRef(IMFAsyncCallback *iface)
{
    struct sink_writer *writer = impl_from_events_callback_IMFAsyncCallback(iface);
    return IMFSinkWriterEx_AddRef(&writer->IMFSinkWriterEx_iface);
}

static ULONG WINAPI sink_writer_events_callback_Release(IMFAsyncCallback *iface)
{
    struct sink_writer *writer = impl_from_events_callback_IMFAsyncCallback(iface);
    return IMFSinkWriterEx_Release(&writer->IMFSinkWriterEx_iface);
}

static HRESULT WINAPI sink_writer_callback_GetParameters(IMFAsyncCallback *iface,
        DWORD *flags, DWORD *queue)
{
    return E_NOTIMPL;
}

static struct stream *sink_writer_get_stream_for_stream_sink(struct sink_writer *writer,
        IMFStreamSink *stream_sink, DWORD *index)
{
    unsigned int i;

    for (i = 0; i < writer->streams.count; ++i)
    {
        if (writer->streams.items[i].stream_sink == stream_sink)
        {
            *index = i;
            return &writer->streams.items[i];
        }
    }

    return NULL;
}

static HRESULT WINAPI sink_writer_events_callback_Invoke(IMFAsyncCallback *iface, IMFAsyncResult *result)
{
    struct sink_writer *writer = impl_from_events_callback_IMFAsyncCallback(iface);
    struct marker_context *context;
    IMFStreamSink *stream_sink;
    MediaEventType event_type;
    struct stream *stream;
    IMFMediaEvent *event;
    LONGLONG timestamp;
    HRESULT status, hr;
    PROPVARIANT value;
    DWORD index;

    TRACE("%p, %p.\n", iface, result);

    stream_sink = (IMFStreamSink *)IMFAsyncResult_GetStateNoAddRef(result);

    if (FAILED(hr = IMFStreamSink_EndGetEvent(stream_sink, result, &event)))
        return hr;

    IMFMediaEvent_GetType(event, &event_type);
    IMFMediaEvent_GetStatus(event, &status);

    TRACE("Got event %lu.\n", event_type);

    PropVariantInit(&value);

    EnterCriticalSection(&writer->cs);

    if (writer->status == S_OK && FAILED(status))
        writer->status = status;

    if (writer->status == S_OK && (stream = sink_writer_get_stream_for_stream_sink(writer, stream_sink, &index)))
    {
        switch (event_type)
        {
            case MEStreamSinkRequestSample:

                timestamp = MFGetSystemTime();

                writer->stats.llLastSinkSampleRequest = timestamp;
                writer->stats.dwNumOutstandingSinkSampleRequests++;
                stream->stats.llLastSinkSampleRequest = timestamp;
                stream->stats.dwNumOutstandingSinkSampleRequests++;

                sink_writer_process_sample(writer, stream);

                break;

            case MEStreamSinkMarker:
                if (FAILED(hr = IMFMediaEvent_GetValue(event, &value))) break;
                if (value.vt != VT_UNKNOWN || !(context = unsafe_impl_from_marker_context_IUnknown(value.punkVal))) break;

                /* This relies on the fact that default marker type is only used for PlaceMarker(). */
                if (context->marker_type == MFSTREAMSINK_MARKER_DEFAULT)
                    IMFSinkWriterCallback_OnMarker(writer->callback, index, context->user_context);

                break;

            default:
                ;
        }
    }

    LeaveCriticalSection(&writer->cs);

    PropVariantClear(&value);

    IMFMediaEvent_Release(event);

    IMFStreamSink_BeginGetEvent(stream_sink, iface, (IUnknown *)stream_sink);

    return S_OK;
}

static const IMFAsyncCallbackVtbl sink_writer_events_callback_vtbl =
{
    sink_writer_callback_QueryInterface,
    sink_writer_events_callback_AddRef,
    sink_writer_events_callback_Release,
    sink_writer_callback_GetParameters,
    sink_writer_events_callback_Invoke,
};

static HRESULT sink_writer_initialize_existing_streams(struct sink_writer *writer, IMFMediaSink *sink)
{
    IMFStreamSink *stream_sink;
    DWORD count = 0, i, index;
    HRESULT hr;

    if (FAILED(hr = IMFMediaSink_GetStreamSinkCount(sink, &count))) return hr;
    if (!count) return S_OK;

    for (i = 0; i < count; ++i)
    {
        if (FAILED(hr = IMFMediaSink_GetStreamSinkByIndex(sink, i, &stream_sink))) break;
        hr = sink_writer_add_stream(writer, stream_sink, &index);
        IMFStreamSink_Release(stream_sink);
        if (FAILED(hr)) break;
    }

    return hr;
}

extern void register_aac_encoder(void);
HRESULT create_sink_writer_from_sink(IMFMediaSink *sink, IMFAttributes *attributes,
        REFIID riid, void **out)
{
    struct sink_writer *object;
    HRESULT hr;

    register_aac_encoder();
    *out = NULL;

    if (!sink)
        return E_INVALIDARG;

    if (!(object = calloc(1, sizeof(*object))))
        return E_OUTOFMEMORY;

    object->IMFSinkWriterEx_iface.lpVtbl = &sink_writer_vtbl;
    object->events_callback.lpVtbl = &sink_writer_events_callback_vtbl;
    object->refcount = 1;
    object->sink = sink;
    IMFMediaSink_AddRef(sink);
    object->stats.cb = sizeof(object->stats);
    InitializeCriticalSection(&object->cs);

    if (attributes)
    {
        IMFAttributes_AddRef((object->attributes = attributes));
        IMFAttributes_GetUnknown(attributes, &MF_SINK_WRITER_ASYNC_CALLBACK,
                &IID_IMFSinkWriterCallback, (void **)&object->callback);
    }

    if (FAILED(hr = sink_writer_initialize_existing_streams(object, sink)))
    {
        IMFSinkWriterEx_Release(&object->IMFSinkWriterEx_iface);
        return hr;
    }

    hr = IMFSinkWriterEx_QueryInterface(&object->IMFSinkWriterEx_iface, riid, out);
    IMFSinkWriterEx_Release(&object->IMFSinkWriterEx_iface);
    return hr;
}

/***********************************************************************
 *      MFCreateSinkWriterFromMediaSink (mfreadwrite.@)
 */
HRESULT WINAPI MFCreateSinkWriterFromMediaSink(IMFMediaSink *sink, IMFAttributes *attributes, IMFSinkWriter **writer)
{
    TRACE("%p, %p, %p.\n", sink, attributes, writer);

    if (!writer)
        return E_INVALIDARG;

    return create_sink_writer_from_sink(sink, attributes, &IID_IMFSinkWriter, (void **)writer);
}

static HRESULT sink_writer_get_sink_factory_class(const WCHAR *url, IMFAttributes *attributes, CLSID *clsid)
{
    static const struct extension_map
    {
        const WCHAR *ext;
        const GUID *guid;
    } ext_map[] =
    {
        { L".mp4", &MFTranscodeContainerType_MPEG4 },
        { L".mp3", &MFTranscodeContainerType_MP3 },
        { L".wav", &MFTranscodeContainerType_WAVE },
        { L".avi", &MFTranscodeContainerType_AVI },
    };
    static const struct
    {
        const GUID *container;
        const CLSID *clsid;
    } class_map[] =
    {
        { &MFTranscodeContainerType_MPEG4, &CLSID_MFMPEG4SinkClassFactory },
        { &MFTranscodeContainerType_MP3, &CLSID_MFMP3SinkClassFactory },
        { &MFTranscodeContainerType_WAVE, &CLSID_MFWAVESinkClassFactory },
        { &MFTranscodeContainerType_AVI, &CLSID_MFAVISinkClassFactory },
    };
    const WCHAR *extension;
    GUID container;
    unsigned int i;

    if (url)
    {
        if (!attributes || FAILED(IMFAttributes_GetGUID(attributes, &MF_TRANSCODE_CONTAINERTYPE, &container)))
        {
            const struct extension_map *map = NULL;

            if (FAILED(PathCchFindExtension(url, PATHCCH_MAX_CCH, &extension))) return E_INVALIDARG;
            if (!extension || !*extension) return E_INVALIDARG;

            for (i = 0; i < ARRAY_SIZE(ext_map); ++i)
            {
                map = &ext_map[i];

                if (!wcsicmp(map->ext, extension))
                    break;
            }

            if (!map)
            {
                WARN("Couldn't find container type for extension %s.\n", debugstr_w(extension));
                return E_INVALIDARG;
            }

            container = *map->guid;
        }
    }
    else
    {
        if (!attributes) return E_INVALIDARG;
        if (FAILED(IMFAttributes_GetGUID(attributes, &MF_TRANSCODE_CONTAINERTYPE, &container))) return E_INVALIDARG;
    }

    for (i = 0; i < ARRAY_SIZE(class_map); ++i)
    {
        if (IsEqualGUID(&container, class_map[i].container))
        {
            *clsid = *class_map[i].clsid;
            return S_OK;
        }
    }

    WARN("Couldn't find factory class for container %s.\n", debugstr_guid(&container));
    return E_INVALIDARG;
}


/* --- Patch lokal: file bytestream with full sharing and a real Close.
   Wine MFCreateFile opens with FILE_SHARE_READ|DELETE only and its
   IMFByteStream::Close is a stub, so the app cannot reopen its own
   output file after Finalize (sharing violation). --- */
struct file_bytestream
{
    IMFByteStream IMFByteStream_iface;
    LONG refcount;
    HANDLE file;
};

static struct file_bytestream *impl_from_file_bytestream(IMFByteStream *iface)
{
    return CONTAINING_RECORD(iface, struct file_bytestream, IMFByteStream_iface);
}

static HRESULT WINAPI file_bytestream_QueryInterface(IMFByteStream *iface, REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IMFByteStream) || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFByteStream_AddRef(iface);
        return S_OK;
    }
    *out = NULL;
    return E_NOINTERFACE;
}

static ULONG WINAPI file_bytestream_AddRef(IMFByteStream *iface)
{
    return InterlockedIncrement(&impl_from_file_bytestream(iface)->refcount);
}

static ULONG WINAPI file_bytestream_Release(IMFByteStream *iface)
{
    struct file_bytestream *stream = impl_from_file_bytestream(iface);
    ULONG refcount = InterlockedDecrement(&stream->refcount);
    if (!refcount)
    {
        if (stream->file != INVALID_HANDLE_VALUE)
            CloseHandle(stream->file);
        free(stream);
    }
    return refcount;
}

static HRESULT WINAPI file_bytestream_GetCapabilities(IMFByteStream *iface, DWORD *capabilities)
{
    *capabilities = MFBYTESTREAM_IS_WRITABLE | MFBYTESTREAM_IS_SEEKABLE | MFBYTESTREAM_DOES_NOT_USE_NETWORK;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_GetLength(IMFByteStream *iface, QWORD *length)
{
    LARGE_INTEGER size;
    if (!GetFileSizeEx(impl_from_file_bytestream(iface)->file, &size))
        return HRESULT_FROM_WIN32(GetLastError());
    *length = size.QuadPart;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_SetLength(IMFByteStream *iface, QWORD length)
{
    struct file_bytestream *stream = impl_from_file_bytestream(iface);
    LARGE_INTEGER pos, old;
    pos.QuadPart = length;
    if (!SetFilePointerEx(stream->file, pos, &old, FILE_BEGIN) || !SetEndOfFile(stream->file))
        return HRESULT_FROM_WIN32(GetLastError());
    SetFilePointerEx(stream->file, old, NULL, FILE_BEGIN);
    return S_OK;
}

static HRESULT WINAPI file_bytestream_GetCurrentPosition(IMFByteStream *iface, QWORD *position)
{
    LARGE_INTEGER zero, pos;
    zero.QuadPart = 0;
    if (!SetFilePointerEx(impl_from_file_bytestream(iface)->file, zero, &pos, FILE_CURRENT))
        return HRESULT_FROM_WIN32(GetLastError());
    *position = pos.QuadPart;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_SetCurrentPosition(IMFByteStream *iface, QWORD position)
{
    LARGE_INTEGER pos;
    pos.QuadPart = position;
    if (!SetFilePointerEx(impl_from_file_bytestream(iface)->file, pos, NULL, FILE_BEGIN))
        return HRESULT_FROM_WIN32(GetLastError());
    return S_OK;
}

static HRESULT WINAPI file_bytestream_IsEndOfStream(IMFByteStream *iface, BOOL *eof)
{
    QWORD pos, len;
    file_bytestream_GetCurrentPosition(iface, &pos);
    file_bytestream_GetLength(iface, &len);
    *eof = pos >= len;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_Read(IMFByteStream *iface, BYTE *buffer, ULONG length, ULONG *read)
{
    DWORD done = 0;
    if (!ReadFile(impl_from_file_bytestream(iface)->file, buffer, length, &done, NULL))
        return HRESULT_FROM_WIN32(GetLastError());
    if (read) *read = done;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_BeginRead(IMFByteStream *iface, BYTE *buffer, ULONG length,
        IMFAsyncCallback *callback, IUnknown *state)
{
    return E_NOTIMPL;
}

static HRESULT WINAPI file_bytestream_EndRead(IMFByteStream *iface, IMFAsyncResult *result, ULONG *read)
{
    return E_NOTIMPL;
}

static HRESULT WINAPI file_bytestream_Write(IMFByteStream *iface, const BYTE *buffer, ULONG length, ULONG *written)
{
    DWORD done = 0;
    if (!WriteFile(impl_from_file_bytestream(iface)->file, buffer, length, &done, NULL))
        return HRESULT_FROM_WIN32(GetLastError());
    if (written) *written = done;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_BeginWrite(IMFByteStream *iface, const BYTE *buffer, ULONG length,
        IMFAsyncCallback *callback, IUnknown *state)
{
    return E_NOTIMPL;
}

static HRESULT WINAPI file_bytestream_EndWrite(IMFByteStream *iface, IMFAsyncResult *result, ULONG *written)
{
    return E_NOTIMPL;
}

static HRESULT WINAPI file_bytestream_Seek(IMFByteStream *iface, MFBYTESTREAM_SEEK_ORIGIN origin,
        LONGLONG offset, DWORD flags, QWORD *position)
{
    LARGE_INTEGER pos, result;
    pos.QuadPart = offset;
    if (!SetFilePointerEx(impl_from_file_bytestream(iface)->file, pos, &result,
            origin == msoBegin ? FILE_BEGIN : FILE_CURRENT))
        return HRESULT_FROM_WIN32(GetLastError());
    if (position) *position = result.QuadPart;
    return S_OK;
}

static HRESULT WINAPI file_bytestream_Flush(IMFByteStream *iface)
{
    FlushFileBuffers(impl_from_file_bytestream(iface)->file);
    return S_OK;
}

static HRESULT WINAPI file_bytestream_Close(IMFByteStream *iface)
{
    struct file_bytestream *stream = impl_from_file_bytestream(iface);
    if (stream->file != INVALID_HANDLE_VALUE)
    {
        CloseHandle(stream->file);
        stream->file = INVALID_HANDLE_VALUE;
    }
    return S_OK;
}

static const IMFByteStreamVtbl file_bytestream_vtbl =
{
    file_bytestream_QueryInterface,
    file_bytestream_AddRef,
    file_bytestream_Release,
    file_bytestream_GetCapabilities,
    file_bytestream_GetLength,
    file_bytestream_SetLength,
    file_bytestream_GetCurrentPosition,
    file_bytestream_SetCurrentPosition,
    file_bytestream_IsEndOfStream,
    file_bytestream_Read,
    file_bytestream_BeginRead,
    file_bytestream_EndRead,
    file_bytestream_Write,
    file_bytestream_BeginWrite,
    file_bytestream_EndWrite,
    file_bytestream_Seek,
    file_bytestream_Flush,
    file_bytestream_Close,
};

static HRESULT create_output_bytestream(const WCHAR *url, IMFByteStream **out)
{
    struct file_bytestream *stream;
    HANDLE file;

    file = CreateFileW(url, GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE)
        return HRESULT_FROM_WIN32(GetLastError());
    if (!(stream = calloc(1, sizeof(*stream))))
    {
        CloseHandle(file);
        return E_OUTOFMEMORY;
    }
    stream->IMFByteStream_iface.lpVtbl = &file_bytestream_vtbl;
    stream->refcount = 1;
    stream->file = file;
    *out = &stream->IMFByteStream_iface;
    return S_OK;
}

HRESULT create_sink_writer_from_url(const WCHAR *url, IMFByteStream *bytestream, IMFAttributes *attributes,
        REFIID riid, void **out)
{
    IMFSinkClassFactory *factory;
    IMFMediaSink *sink;
    CLSID clsid;
    HRESULT hr;

    *out = NULL;

    if (!url && !bytestream)
        return E_INVALIDARG;

    if (FAILED(hr = sink_writer_get_sink_factory_class(url, attributes, &clsid))) return hr;

    if (FAILED(hr = CoCreateInstance(&clsid, NULL, CLSCTX_INPROC_SERVER, &IID_IMFSinkClassFactory, (void **)&factory)))
    {
        WARN("Failed to create a sink factory, hr %#lx.\n", hr);
        return hr;
    }

    if (bytestream)
        IMFByteStream_AddRef(bytestream);
    else if (FAILED(hr = create_output_bytestream(url, &bytestream)))
    {
        WARN("Failed to create output file stream, hr %#lx.\n", hr);
        IMFSinkClassFactory_Release(factory);
        return hr;
    }

    hr = IMFSinkClassFactory_CreateMediaSink(factory, bytestream, NULL, NULL, &sink);
    IMFSinkClassFactory_Release(factory);
    IMFByteStream_Release(bytestream);
    if (FAILED(hr))
    {
        WARN("Failed to create a sink, hr %#lx.\n", hr);
        return hr;
    }

    hr = create_sink_writer_from_sink(sink, attributes, riid, out);
    IMFMediaSink_Release(sink);
    if (SUCCEEDED(hr) && url)
    {
        struct sink_writer *w = impl_from_IMFSinkWriterEx((IMFSinkWriterEx *)*out);
        size_t len = wcslen(url) + 1;
        if ((w->output_url = malloc(len * sizeof(WCHAR))))
            memcpy(w->output_url, url, len * sizeof(WCHAR));
    }

    return hr;
}

/***********************************************************************
 *      MFCreateSinkWriterFromURL (mfreadwrite.@)
 */
HRESULT WINAPI MFCreateSinkWriterFromURL(const WCHAR *url, IMFByteStream *bytestream, IMFAttributes *attributes,
        IMFSinkWriter **writer)
{
    TRACE("%s, %p, %p, %p.\n", debugstr_w(url), bytestream, attributes, writer);

    if (!writer)
        return E_INVALIDARG;

    return create_sink_writer_from_url(url, bytestream, attributes, &IID_IMFSinkWriter, (void **)writer);
}
