/* Local AAC encoder MFT for Wine: Wine registers no AAC encoder transform,
   so IMFSinkWriter cannot encode audio. This transform pipes PCM to the
   official Windows ffmpeg.exe placed next to the app and returns ADTS
   AAC frames. Registered locally with MFTRegisterLocal. */
#define COBJMACROS
#include <windows.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mftransform.h>
#include <mferror.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct aac_encoder
{
    IMFTransform IMFTransform_iface;
    LONG refcount;
    IMFMediaType *input_type;
    IMFMediaType *output_type;
    UINT32 channels;
    UINT32 sample_rate;
    BYTE *pcm;
    size_t pcm_len, pcm_cap;
    HANDLE proc;
    HANDLE stdin_write;
    HANDLE stdout_read;
    BYTE *adts;
    size_t adts_len, adts_cap, adts_pos;
    BOOL draining;
    BOOL started;
    LONGLONG next_pts;
};

static struct aac_encoder *impl_from_aac(IMFTransform *iface)
{
    return CONTAINING_RECORD(iface, struct aac_encoder, IMFTransform_iface);
}

static BOOL buffer_append(BYTE **buf, size_t *len, size_t *cap, const BYTE *data, size_t size)
{
    if (*len + size > *cap)
    {
        size_t new_cap = (*len + size) * 2 + 4096;
        BYTE *new_buf = realloc(*buf, new_cap);
        if (!new_buf) return FALSE;
        *buf = new_buf;
        *cap = new_cap;
    }
    memcpy(*buf + *len, data, size);
    *len += size;
    return TRUE;
}

/* Deferred encode: accumulate PCM, encode file-to-file on drain.
   Pipe streaming deadlocked in Wine when both pipe buffers filled. */
static BOOL aac_encode_all(struct aac_encoder *enc)
{
    WCHAR exe_dir[MAX_PATH], cmd[2048], temp_dir[MAX_PATH], pcm_path[MAX_PATH], aac_path[MAX_PATH];
    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    HANDLE file;
    DWORD len, written, read;
    BYTE chunk[8192];

    if (enc->started)
        return TRUE;
    enc->started = TRUE;

    GetTempPathW(MAX_PATH, temp_dir);
    if (!GetTempFileNameW(temp_dir, L"lca", 0, pcm_path))
        return FALSE;
    if (!GetTempFileNameW(temp_dir, L"lcb", 0, aac_path))
        return FALSE;
    file = CreateFileW(pcm_path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE)
        return FALSE;
    WriteFile(file, enc->pcm, enc->pcm_len, &written, NULL);
    CloseHandle(file);
    enc->pcm_len = 0;

    len = GetModuleFileNameW(NULL, exe_dir, MAX_PATH);
    while (len && exe_dir[len - 1] != L'\\') len--;
    exe_dir[len] = 0;
    swprintf(cmd, 2048,
        L"\"%lsffmpeg.exe\" -hide_banner -loglevel error -y -f s16le -ar %u -ac %u -i \"%ls\" "
        L"-c:a aac -profile:a aac_low -ar 48000 -ac 2 -b:a 128k -f adts \"%ls\"",
        exe_dir, enc->sample_rate ? enc->sample_rate : 48000,
        enc->channels ? enc->channels : 2, pcm_path, aac_path);
    memset(&si, 0, sizeof(si));
    si.cb = sizeof(si);
    if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, NULL, &si, &pi))
    {
        fprintf(stderr, "aac_mft: CreateProcess ffmpeg failed %lu cmd=%ls\n", GetLastError(), cmd);
        DeleteFileW(pcm_path);
        DeleteFileW(aac_path);
        return FALSE;
    }
    fprintf(stderr, "aac_mft: ffmpeg started pcm=%zu\n", enc->pcm_len);
    WaitForSingleObject(pi.hProcess, 120000);
    fprintf(stderr, "aac_mft: ffmpeg done\n");
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);

    file = CreateFileW(aac_path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file != INVALID_HANDLE_VALUE)
    {
        while (ReadFile(file, chunk, sizeof(chunk), &read, NULL) && read)
            buffer_append(&enc->adts, &enc->adts_len, &enc->adts_cap, chunk, read);
        CloseHandle(file);
    }
    DeleteFileW(pcm_path);
    DeleteFileW(aac_path);
    return enc->adts_len > 0;
}

static size_t aac_read_frame(struct aac_encoder *enc, BOOL flush)
{
    size_t frame_len;
    if (!flush)
        return 0;
    if (!aac_encode_all(enc))
        return 0;
    for (;;)
    {
        if (enc->adts_len - enc->adts_pos < 7)
            return 0;
        if (enc->adts[enc->adts_pos] != 0xFF || (enc->adts[enc->adts_pos + 1] & 0xF0) != 0xF0)
        {
            enc->adts_pos++;
            continue;
        }
        frame_len = ((enc->adts[enc->adts_pos + 3] & 3) << 11)
                  | (enc->adts[enc->adts_pos + 4] << 3)
                  | (enc->adts[enc->adts_pos + 5] >> 5);
        if (!frame_len || enc->adts_len - enc->adts_pos < frame_len)
            return 0;
        return frame_len;
    }
}

static HRESULT WINAPI aac_QueryInterface(IMFTransform *iface, REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IMFTransform) || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IMFTransform_AddRef(iface);
        return S_OK;
    }
    *out = NULL;
    return E_NOINTERFACE;
}
static ULONG WINAPI aac_AddRef(IMFTransform *iface)
{
    return InterlockedIncrement(&impl_from_aac(iface)->refcount);
}
static ULONG WINAPI aac_Release(IMFTransform *iface)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    ULONG refcount = InterlockedDecrement(&enc->refcount);
    if (!refcount)
    {
        if (enc->stdin_write && enc->stdin_write != INVALID_HANDLE_VALUE)
            CloseHandle(enc->stdin_write);
        if (enc->stdout_read) CloseHandle(enc->stdout_read);
        if (enc->proc) { TerminateProcess(enc->proc, 0); CloseHandle(enc->proc); }
        if (enc->input_type) IMFMediaType_Release(enc->input_type);
        if (enc->output_type) IMFMediaType_Release(enc->output_type);
        free(enc->pcm);
        free(enc->adts);
        free(enc);
    }
    return refcount;
}
static HRESULT WINAPI aac_GetStreamLimits(IMFTransform *iface, DWORD *in_min, DWORD *in_max, DWORD *out_min, DWORD *out_max)
{
    *in_min = *in_max = *out_min = *out_max = 1;
    return S_OK;
}
static HRESULT WINAPI aac_GetStreamCount(IMFTransform *iface, DWORD *inputs, DWORD *outputs)
{
    *inputs = *outputs = 1;
    return S_OK;
}
static HRESULT WINAPI aac_GetStreamIDs(IMFTransform *iface, DWORD in_size, DWORD *in_ids, DWORD out_size, DWORD *out_ids)
{
    if (in_size) in_ids[0] = 0;
    if (out_size) out_ids[0] = 0;
    return S_OK;
}
static HRESULT WINAPI aac_GetInputStreamInfo(IMFTransform *iface, DWORD id, MFT_INPUT_STREAM_INFO *info)
{
    memset(info, 0, sizeof(*info));
    info->cbSize = 4096;
    info->cbAlignment = 1;
    return S_OK;
}
static HRESULT WINAPI aac_GetOutputStreamInfo(IMFTransform *iface, DWORD id, MFT_OUTPUT_STREAM_INFO *info)
{
    memset(info, 0, sizeof(*info));
    info->cbSize = 8192;
    info->cbAlignment = 1;
    return S_OK;
}
static HRESULT WINAPI aac_GetAttributes(IMFTransform *iface, IMFAttributes **attributes)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_GetInputStreamAttributes(IMFTransform *iface, DWORD id, IMFAttributes **attributes)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_GetOutputStreamAttributes(IMFTransform *iface, DWORD id, IMFAttributes **attributes)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_DeleteInputStream(IMFTransform *iface, DWORD id)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_AddInputStreams(IMFTransform *iface, DWORD streams, DWORD *ids)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_GetInputAvailableType(IMFTransform *iface, DWORD id, DWORD index, IMFMediaType **type)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    if (index) return MF_E_NO_MORE_TYPES;
    if (!enc->input_type) return MF_E_TRANSFORM_TYPE_NOT_SET;
    IMFMediaType_AddRef((*type = enc->input_type));
    return S_OK;
}
static HRESULT WINAPI aac_GetOutputAvailableType(IMFTransform *iface, DWORD id, DWORD index, IMFMediaType **type)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    if (index) return MF_E_NO_MORE_TYPES;
    if (!enc->output_type) return MF_E_TRANSFORM_TYPE_NOT_SET;
    IMFMediaType_AddRef((*type = enc->output_type));
    return S_OK;
}
static HRESULT WINAPI aac_SetInputType(IMFTransform *iface, DWORD id, IMFMediaType *type, DWORD flags)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    GUID subtype;
    if (!type)
    {
        if (enc->input_type) IMFMediaType_Release(enc->input_type);
        enc->input_type = NULL;
        return S_OK;
    }
    if (FAILED(IMFMediaType_GetGUID(type, &MF_MT_SUBTYPE, &subtype))
            || !IsEqualGUID(&subtype, &MFAudioFormat_PCM))
        return MF_E_INVALIDMEDIATYPE;
    if (flags & MFT_SET_TYPE_TEST_ONLY)
        return S_OK;
    IMFMediaType_AddRef(type);
    if (enc->input_type) IMFMediaType_Release(enc->input_type);
    enc->input_type = type;
    IMFMediaType_GetUINT32(type, &MF_MT_AUDIO_NUM_CHANNELS, &enc->channels);
    IMFMediaType_GetUINT32(type, &MF_MT_AUDIO_SAMPLES_PER_SECOND, &enc->sample_rate);
    return S_OK;
}
static HRESULT WINAPI aac_SetOutputType(IMFTransform *iface, DWORD id, IMFMediaType *type, DWORD flags)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    GUID subtype;
    if (!type)
    {
        if (enc->output_type) IMFMediaType_Release(enc->output_type);
        enc->output_type = NULL;
        return S_OK;
    }
    if (FAILED(IMFMediaType_GetGUID(type, &MF_MT_SUBTYPE, &subtype))
            || !IsEqualGUID(&subtype, &MFAudioFormat_AAC))
        return MF_E_INVALIDMEDIATYPE;
    if (flags & MFT_SET_TYPE_TEST_ONLY)
        return S_OK;
    IMFMediaType_AddRef(type);
    if (enc->output_type) IMFMediaType_Release(enc->output_type);
    enc->output_type = type;
    IMFMediaType_GetUINT32(type, &MF_MT_AUDIO_NUM_CHANNELS, &enc->channels);
    IMFMediaType_GetUINT32(type, &MF_MT_AUDIO_SAMPLES_PER_SECOND, &enc->sample_rate);
    return S_OK;
}
static HRESULT WINAPI aac_GetInputCurrentType(IMFTransform *iface, DWORD id, IMFMediaType **type)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    if (!enc->input_type) return MF_E_TRANSFORM_TYPE_NOT_SET;
    IMFMediaType_AddRef((*type = enc->input_type));
    return S_OK;
}
static HRESULT WINAPI aac_GetOutputCurrentType(IMFTransform *iface, DWORD id, IMFMediaType **type)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    if (!enc->output_type) return MF_E_TRANSFORM_TYPE_NOT_SET;
    IMFMediaType_AddRef((*type = enc->output_type));
    return S_OK;
}
static HRESULT WINAPI aac_GetInputStatus(IMFTransform *iface, DWORD id, DWORD *flags)
{
    *flags = MFT_INPUT_STATUS_ACCEPT_DATA;
    return S_OK;
}
static HRESULT WINAPI aac_GetOutputStatus(IMFTransform *iface, DWORD *flags)
{
    *flags = MFT_OUTPUT_STATUS_SAMPLE_READY;
    return S_OK;
}
static HRESULT WINAPI aac_SetOutputBounds(IMFTransform *iface, LONGLONG lower, LONGLONG upper)
{
    return E_NOTIMPL;
}
static HRESULT WINAPI aac_ProcessEvent(IMFTransform *iface, DWORD id, IMFMediaEvent *event)
{
    return S_OK;
}
static HRESULT WINAPI aac_ProcessMessage(IMFTransform *iface, MFT_MESSAGE_TYPE message, ULONG_PTR param)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    if (message == MFT_MESSAGE_COMMAND_DRAIN)
        enc->draining = TRUE;
    if (message == MFT_MESSAGE_COMMAND_FLUSH)
    {
        enc->pcm_len = 0;
        enc->adts_len = enc->adts_pos = 0;
        enc->draining = FALSE;
    }
    return S_OK;
}
static HRESULT WINAPI aac_ProcessInput(IMFTransform *iface, DWORD id, IMFSample *sample, DWORD flags)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    IMFMediaBuffer *buffer;
    BYTE *data;
    DWORD length;
    HRESULT hr;
    if (!enc->input_type || !enc->output_type)
        return MF_E_TRANSFORM_TYPE_NOT_SET;
    if (FAILED(hr = IMFSample_ConvertToContiguousBuffer(sample, &buffer)))
        return hr;
    hr = IMFMediaBuffer_Lock(buffer, &data, NULL, &length);
    if (SUCCEEDED(hr))
    {
        if (!buffer_append(&enc->pcm, &enc->pcm_len, &enc->pcm_cap, data, length))
            hr = E_OUTOFMEMORY;
        IMFMediaBuffer_Unlock(buffer);
    }
    IMFMediaBuffer_Release(buffer);
    return hr;
}
static HRESULT WINAPI aac_ProcessOutput(IMFTransform *iface, DWORD flags, DWORD count,
        MFT_OUTPUT_DATA_BUFFER *samples, DWORD *status)
{
    struct aac_encoder *enc = impl_from_aac(iface);
    IMFMediaBuffer *buffer;
    BYTE *data;
    size_t frame_len;
    DWORD max_length;
    HRESULT hr;

    if (count != 1 || !samples->pSample)
        return E_INVALIDARG;
    /* Encode only when a full AAC frame of PCM is buffered, or draining. */
    {
        size_t frame_bytes = 1024 * (enc->channels ? enc->channels : 2) * 2;
        if (!enc->draining && enc->pcm_len < frame_bytes
                && enc->adts_len - enc->adts_pos < 7)
            return MF_E_TRANSFORM_NEED_MORE_INPUT;
    }
    frame_len = aac_read_frame(enc, enc->draining);
    if (!frame_len)
        return MF_E_TRANSFORM_NEED_MORE_INPUT;

    if (FAILED(hr = IMFSample_ConvertToContiguousBuffer(samples->pSample, &buffer)))
        return hr;
    hr = IMFMediaBuffer_Lock(buffer, &data, &max_length, NULL);
    if (SUCCEEDED(hr))
    {
        if (frame_len > max_length)
            hr = MF_E_BUFFERTOOSMALL;
        else
        {
            memcpy(data, enc->adts + enc->adts_pos, frame_len);
            IMFMediaBuffer_SetCurrentLength(buffer, frame_len);
        }
        IMFMediaBuffer_Unlock(buffer);
    }
    IMFMediaBuffer_Release(buffer);
    if (FAILED(hr))
        return hr;
    enc->adts_pos += frame_len;
    if (enc->adts_pos == enc->adts_len)
        enc->adts_pos = enc->adts_len = 0;
    IMFSample_SetSampleTime(samples->pSample, enc->next_pts);
    IMFSample_SetSampleDuration(samples->pSample,
        1024LL * 10000000 / (enc->sample_rate ? enc->sample_rate : 48000));
    enc->next_pts += 1024LL * 10000000 / (enc->sample_rate ? enc->sample_rate : 48000);
    samples->dwStatus = 0;
    *status = 0;
    return S_OK;
}

static const IMFTransformVtbl aac_vtbl =
{
    aac_QueryInterface, aac_AddRef, aac_Release,
    aac_GetStreamLimits, aac_GetStreamCount, aac_GetStreamIDs,
    aac_GetInputStreamInfo, aac_GetOutputStreamInfo,
    aac_GetAttributes, aac_GetInputStreamAttributes, aac_GetOutputStreamAttributes,
    aac_DeleteInputStream, aac_AddInputStreams,
    aac_GetInputAvailableType, aac_GetOutputAvailableType,
    aac_SetInputType, aac_SetOutputType,
    aac_GetInputCurrentType, aac_GetOutputCurrentType,
    aac_GetInputStatus, aac_GetOutputStatus, aac_SetOutputBounds,
    aac_ProcessEvent, aac_ProcessMessage, aac_ProcessInput, aac_ProcessOutput,
};

struct aac_factory { IClassFactory IClassFactory_iface; LONG refcount; };
static HRESULT WINAPI aac_factory_QueryInterface(IClassFactory *iface, REFIID riid, void **out)
{
    if (IsEqualIID(riid, &IID_IClassFactory) || IsEqualIID(riid, &IID_IUnknown))
    {
        *out = iface;
        IClassFactory_AddRef(iface);
        return S_OK;
    }
    *out = NULL;
    return E_NOINTERFACE;
}
static ULONG WINAPI aac_factory_AddRef(IClassFactory *iface)
{
    return InterlockedIncrement(&CONTAINING_RECORD(iface, struct aac_factory, IClassFactory_iface)->refcount);
}
static ULONG WINAPI aac_factory_Release(IClassFactory *iface)
{
    return InterlockedDecrement(&CONTAINING_RECORD(iface, struct aac_factory, IClassFactory_iface)->refcount);
}
static HRESULT WINAPI aac_factory_CreateInstance(IClassFactory *iface, IUnknown *outer, REFIID riid, void **out)
{
    struct aac_encoder *enc;
    HRESULT hr;
    if (outer) return CLASS_E_NOAGGREGATION;
    if (!(enc = calloc(1, sizeof(*enc))))
        return E_OUTOFMEMORY;
    enc->IMFTransform_iface.lpVtbl = &aac_vtbl;
    enc->refcount = 1;
    enc->stdin_write = INVALID_HANDLE_VALUE;
    hr = IMFTransform_QueryInterface(&enc->IMFTransform_iface, riid, out);
    IMFTransform_Release(&enc->IMFTransform_iface);
    return hr;
}
static HRESULT WINAPI aac_factory_LockServer(IClassFactory *iface, BOOL lock)
{
    return S_OK;
}
static const IClassFactoryVtbl aac_factory_vtbl =
{
    aac_factory_QueryInterface, aac_factory_AddRef, aac_factory_Release,
    aac_factory_CreateInstance, aac_factory_LockServer,
};
static struct aac_factory aac_factory_obj = { { &aac_factory_vtbl }, 1 };

void register_aac_encoder(void)
{
    static BOOL done;
    MFT_REGISTER_TYPE_INFO input = { MFMediaType_Audio, MFAudioFormat_PCM };
    MFT_REGISTER_TYPE_INFO output = { MFMediaType_Audio, MFAudioFormat_AAC };
    if (done) return;
    done = TRUE;
    MFTRegisterLocal(&aac_factory_obj.IClassFactory_iface, &MFT_CATEGORY_AUDIO_ENCODER,
        L"Luke AAC Encoder (ffmpeg pipe)", MFT_ENUM_FLAG_SYNCMFT,
        1, &input, 1, &output);
}
