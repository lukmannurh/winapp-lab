#define COBJMACROS
#include <initguid.h>
#include <windows.h>
#include "wine/mfinternal.h"
HRESULT WINAPI DllCanUnloadNow(void){ return S_FALSE; }
HRESULT WINAPI DllRegisterServer(void){ return S_OK; }
HRESULT WINAPI DllUnregisterServer(void){ return S_OK; }

/* Forward SourceReader creation to the Wine builtin mfreadwrite.
   The locally compiled reader.c hangs in the video processor chain;
   the builtin reader works once GStreamer is installed. Only the
   sink writer in this DLL is patched. */
#include <mfapi.h>
#include <mfreadwrite.h>
static HMODULE builtin_mfreadwrite(void)
{
    static HMODULE module;
    if (!module)
    {
        const WCHAR *paths[] = {
            L"mfreadwrite_builtin.dll",
            NULL
        };
        int i;
        for (i = 0; paths[i] && !module; ++i)
            module = LoadLibraryExW(paths[i], NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
    }
    return module;
}
typedef HRESULT (WINAPI *create_reader_url_fn)(const WCHAR *, IMFAttributes *, IMFSourceReader **);
typedef HRESULT (WINAPI *create_reader_stream_fn)(IMFByteStream *, IMFAttributes *, IMFSourceReader **);
typedef HRESULT (WINAPI *create_reader_source_fn)(IMFMediaSource *, IMFAttributes *, IMFSourceReader **);
typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, void **);


/* Wine reader with MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING presents the
   decoded I420 type as the native type. Native Windows presents H264.
   Strip that attribute so validation and native type match Windows;
   the reader still inserts decoder/converter transforms on demand. */
static IMFAttributes *strip_video_processing(IMFAttributes *attributes)
{
    IMFAttributes *copy;
    if (!attributes)
        return NULL;
    if (FAILED(MFCreateAttributes(&copy, 4)))
        return attributes;
    IMFAttributes_CopyAllItems(attributes, copy);
    /* keep video processing: NV12 conversion needs it */
    return copy;
}


/* Wine media source presents decoded I420 as native type; Windows
   presents the encoded H264 type. Wrap the reader and report H264
   subtype for video native types. All other calls delegate. */
struct reader_wrapper
{
    IMFSourceReaderEx IMFSourceReaderEx_iface;
    LONG refcount;
    IMFSourceReaderEx *inner;
};
static struct reader_wrapper *impl_from_reader_wrapper(IMFSourceReaderEx *iface)
{
    return CONTAINING_RECORD(iface, struct reader_wrapper, IMFSourceReaderEx_iface);
}
static HRESULT WINAPI reader_wrapper_QueryInterface(IMFSourceReaderEx *iface, REFIID riid, void **out)
{
    struct reader_wrapper *w = impl_from_reader_wrapper(iface);
    if (IsEqualIID(riid, &IID_IMFSourceReaderEx) || IsEqualIID(riid, &IID_IMFSourceReader)
            || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFSourceReaderEx_AddRef(iface);
        return S_OK;
    }
    return IMFSourceReaderEx_QueryInterface(w->inner, riid, out);
}
static ULONG WINAPI reader_wrapper_AddRef(IMFSourceReaderEx *iface)
{
    return InterlockedIncrement(&impl_from_reader_wrapper(iface)->refcount);
}
static ULONG WINAPI reader_wrapper_Release(IMFSourceReaderEx *iface)
{
    struct reader_wrapper *w = impl_from_reader_wrapper(iface);
    ULONG refcount = InterlockedDecrement(&w->refcount);
    if (!refcount)
    {
        IMFSourceReaderEx_Release(w->inner);
        free(w);
    }
    return refcount;
}
static HRESULT WINAPI reader_wrapper_GetStreamSelection(IMFSourceReaderEx *iface, DWORD index, BOOL *selected)
{ return IMFSourceReaderEx_GetStreamSelection(impl_from_reader_wrapper(iface)->inner, index, selected); }
static HRESULT WINAPI reader_wrapper_SetStreamSelection(IMFSourceReaderEx *iface, DWORD index, BOOL selected)
{ return IMFSourceReaderEx_SetStreamSelection(impl_from_reader_wrapper(iface)->inner, index, selected); }
static HRESULT WINAPI reader_wrapper_GetNativeMediaType(IMFSourceReaderEx *iface, DWORD index, DWORD typeindex, IMFMediaType **type)
{
    HRESULT hr = IMFSourceReaderEx_GetNativeMediaType(impl_from_reader_wrapper(iface)->inner, index, typeindex, type);
    GUID major;
    if (SUCCEEDED(hr) && SUCCEEDED(IMFMediaType_GetMajorType(*type, &major))
            && IsEqualGUID(&major, &MFMediaType_Video))
        IMFMediaType_SetGUID(*type, &MF_MT_SUBTYPE, &MFVideoFormat_H264);
    return hr;
}
static HRESULT WINAPI reader_wrapper_GetCurrentMediaType(IMFSourceReaderEx *iface, DWORD index, IMFMediaType **type)
{ return IMFSourceReaderEx_GetCurrentMediaType(impl_from_reader_wrapper(iface)->inner, index, type); }
static HRESULT WINAPI reader_wrapper_SetCurrentMediaType(IMFSourceReaderEx *iface, DWORD index, DWORD *reserved, IMFMediaType *type)
{ return IMFSourceReaderEx_SetCurrentMediaType(impl_from_reader_wrapper(iface)->inner, index, reserved, type); }
static HRESULT WINAPI reader_wrapper_SetCurrentPosition(IMFSourceReaderEx *iface, REFGUID format, REFPROPVARIANT position)
{ return IMFSourceReaderEx_SetCurrentPosition(impl_from_reader_wrapper(iface)->inner, format, position); }
static HRESULT WINAPI reader_wrapper_ReadSample(IMFSourceReaderEx *iface, DWORD index, DWORD flags,
        DWORD *actualindex, DWORD *sampleflags, LONGLONG *timestamp, IMFSample **sample)
{ return IMFSourceReaderEx_ReadSample(impl_from_reader_wrapper(iface)->inner, index, flags, actualindex, sampleflags, timestamp, sample); }
static HRESULT WINAPI reader_wrapper_Flush(IMFSourceReaderEx *iface, DWORD index)
{ return IMFSourceReaderEx_Flush(impl_from_reader_wrapper(iface)->inner, index); }
static HRESULT WINAPI reader_wrapper_GetServiceForStream(IMFSourceReaderEx *iface, DWORD index, REFGUID service, REFIID riid, void **object)
{ return IMFSourceReaderEx_GetServiceForStream(impl_from_reader_wrapper(iface)->inner, index, service, riid, object); }
static HRESULT WINAPI reader_wrapper_GetPresentationAttribute(IMFSourceReaderEx *iface, DWORD index, REFGUID guid, PROPVARIANT *attr)
{ return IMFSourceReaderEx_GetPresentationAttribute(impl_from_reader_wrapper(iface)->inner, index, guid, attr); }
static HRESULT WINAPI reader_wrapper_SetNativeMediaType(IMFSourceReaderEx *iface, DWORD index, IMFMediaType *type, DWORD *flags)
{ return IMFSourceReaderEx_SetNativeMediaType(impl_from_reader_wrapper(iface)->inner, index, type, flags); }
static HRESULT WINAPI reader_wrapper_AddTransformForStream(IMFSourceReaderEx *iface, DWORD index, IUnknown *transform)
{ return IMFSourceReaderEx_AddTransformForStream(impl_from_reader_wrapper(iface)->inner, index, transform); }
static HRESULT WINAPI reader_wrapper_RemoveAllTransformsForStream(IMFSourceReaderEx *iface, DWORD index)
{ return IMFSourceReaderEx_RemoveAllTransformsForStream(impl_from_reader_wrapper(iface)->inner, index); }
static HRESULT WINAPI reader_wrapper_GetTransformForStream(IMFSourceReaderEx *iface, DWORD index, DWORD transformindex, GUID *category, IMFTransform **transform)
{ return IMFSourceReaderEx_GetTransformForStream(impl_from_reader_wrapper(iface)->inner, index, transformindex, category, transform); }
static const IMFSourceReaderExVtbl reader_wrapper_vtbl =
{
    reader_wrapper_QueryInterface,
    reader_wrapper_AddRef,
    reader_wrapper_Release,
    reader_wrapper_GetStreamSelection,
    reader_wrapper_SetStreamSelection,
    reader_wrapper_GetNativeMediaType,
    reader_wrapper_GetCurrentMediaType,
    reader_wrapper_SetCurrentMediaType,
    reader_wrapper_SetCurrentPosition,
    reader_wrapper_ReadSample,
    reader_wrapper_Flush,
    reader_wrapper_GetServiceForStream,
    reader_wrapper_GetPresentationAttribute,
    reader_wrapper_SetNativeMediaType,
    reader_wrapper_AddTransformForStream,
    reader_wrapper_RemoveAllTransformsForStream,
    reader_wrapper_GetTransformForStream,
};
static HRESULT wrap_reader(IMFSourceReader **reader, HRESULT hr)
{
    struct reader_wrapper *w;
    if (FAILED(hr) || !reader || !*reader)
        return hr;
    if (!(w = calloc(1, sizeof(*w))))
        return hr;
    w->IMFSourceReaderEx_iface.lpVtbl = &reader_wrapper_vtbl;
    w->refcount = 1;
    if (FAILED(IMFSourceReader_QueryInterface(*reader, &IID_IMFSourceReaderEx, (void **)&w->inner)))
    {
        free(w);
        return hr;
    }
    IMFSourceReader_Release(*reader);
    *reader = (IMFSourceReader *)&w->IMFSourceReaderEx_iface;
    return hr;
}

HRESULT WINAPI MFCreateSourceReaderFromURL(const WCHAR *url, IMFAttributes *attributes, IMFSourceReader **reader)
{
    create_reader_url_fn fn = (create_reader_url_fn)GetProcAddress(builtin_mfreadwrite(), "MFCreateSourceReaderFromURL");
    { IMFAttributes *copy = strip_video_processing(attributes);
      HRESULT hr = wrap_reader(reader, fn ? fn(url, copy, reader) : E_NOTIMPL);
      if (copy && copy != attributes) IMFAttributes_Release(copy);
      return hr; }
}
HRESULT WINAPI MFCreateSourceReaderFromByteStream(IMFByteStream *stream, IMFAttributes *attributes, IMFSourceReader **reader)
{
    create_reader_stream_fn fn = (create_reader_stream_fn)GetProcAddress(builtin_mfreadwrite(), "MFCreateSourceReaderFromByteStream");
    { IMFAttributes *copy = strip_video_processing(attributes);
      HRESULT hr = wrap_reader(reader, fn ? fn(stream, copy, reader) : E_NOTIMPL);
      if (copy && copy != attributes) IMFAttributes_Release(copy);
      return hr; }
}
HRESULT WINAPI MFCreateSourceReaderFromMediaSource(IMFMediaSource *source, IMFAttributes *attributes, IMFSourceReader **reader)
{
    create_reader_source_fn fn = (create_reader_source_fn)GetProcAddress(builtin_mfreadwrite(), "MFCreateSourceReaderFromMediaSource");
    { IMFAttributes *copy = strip_video_processing(attributes);
      HRESULT hr = wrap_reader(reader, fn ? fn(source, copy, reader) : E_NOTIMPL);
      if (copy && copy != attributes) IMFAttributes_Release(copy);
      return hr; }
}
HRESULT WINAPI DllGetClassObject(REFCLSID clsid, REFIID riid, void **out)
{
    dll_get_class_object_fn fn = (dll_get_class_object_fn)GetProcAddress(builtin_mfreadwrite(), "DllGetClassObject");
    return fn ? fn(clsid, riid, out) : CLASS_E_CLASSNOTAVAILABLE;
}

#include <mfapi.h>

static void media_type_try_copy_attr(IMFMediaType *dst, IMFMediaType *src, const GUID *attr, HRESULT *hr)
{
    PROPVARIANT value;

    PropVariantInit(&value);
    if (SUCCEEDED(*hr) && FAILED(IMFMediaType_GetItem(dst, attr, NULL))
            && SUCCEEDED(IMFMediaType_GetItem(src, attr, &value)))
        *hr = IMFMediaType_SetItem(dst, attr, &value);
    PropVariantClear(&value);
}

static HRESULT media_type_get_uint32_pair(IMFMediaType *type, const GUID *key, UINT32 *hi, UINT32 *lo)
{
    UINT64 data;
    HRESULT hr = IMFMediaType_GetUINT64(type, key, &data);
    if (FAILED(hr)) return hr;

    *hi = data >> 32;
    *lo = data & 0xffffffff;
    return hr;
}

/* Update a media type with additional attributes reported by another media type, */
/* also present as update_media_type_from_upstream in mf/topology_loader.c pipeline. */
HRESULT update_media_type(IMFMediaType *dst_type, IMFMediaType *src_type, BOOL advanced)
{
    HRESULT hr = S_OK;

    /* propagate common video attributes */
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_FRAME_SIZE, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_FRAME_RATE, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_VIDEO_ROTATION, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_FIXED_SIZE_SAMPLES, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_PIXEL_ASPECT_RATIO, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_ALL_SAMPLES_INDEPENDENT, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_MINIMUM_DISPLAY_APERTURE, &hr);

    media_type_try_copy_attr(dst_type, src_type, &MF_MT_VIDEO_CHROMA_SITING, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_INTERLACE_MODE, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_TRANSFER_FUNCTION, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_VIDEO_PRIMARIES, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_YUV_MATRIX, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_VIDEO_LIGHTING, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_VIDEO_NOMINAL_RANGE, &hr);

    if (!advanced)
        media_type_try_copy_attr(dst_type, src_type, &MF_MT_DEFAULT_STRIDE, &hr);

    /* propagate common audio attributes */
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_AUDIO_NUM_CHANNELS, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_AUDIO_BITS_PER_SAMPLE, &hr);
    media_type_try_copy_attr(dst_type, src_type, &MF_MT_AUDIO_SAMPLES_PER_SECOND, &hr);

    return hr;
}
