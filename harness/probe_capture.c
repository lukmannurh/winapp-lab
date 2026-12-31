#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <stdio.h>
#include <dxgi1_2.h>
#include <d3d11.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>

typedef HRESULT (WINAPI *PFN_RoGetActivationFactory)(void*, REFIID, void**);
typedef HRESULT (WINAPI *PFN_WindowsCreateString)(PCWSTR, UINT32, void**);
typedef HRESULT (WINAPI *PFN_RoInitialize)(int);

int main(void){
    CoInitializeEx(NULL, COINIT_MULTITHREADED);
    /* DXGI adapter, output, DuplicateOutput */
    IDXGIFactory1 *fac=NULL;
    HRESULT hr=CreateDXGIFactory1(&IID_IDXGIFactory1,(void**)&fac);
    printf("CreateDXGIFactory1 hr=0x%08lx\n",(unsigned long)hr);
    IDXGIAdapter1 *ad=NULL;
    if(SUCCEEDED(hr)) hr=IDXGIFactory1_EnumAdapters1(fac,0,&ad);
    printf("EnumAdapters1 hr=0x%08lx\n",(unsigned long)hr);
    if(ad){ DXGI_ADAPTER_DESC1 d; IDXGIAdapter1_GetDesc1(ad,&d);
        printf("adapter=%ls vendor=0x%04x device=0x%04x flags=0x%x\n",d.Description,d.VendorId,d.DeviceId,d.Flags); }
    IDXGIOutput *out=NULL;
    if(ad) hr=IDXGIAdapter1_EnumOutputs(ad,0,&out);
    printf("EnumOutputs hr=0x%08lx\n",(unsigned long)hr);
    ID3D11Device *dev=NULL; ID3D11DeviceContext *ctx=NULL;
    D3D_FEATURE_LEVEL fl;
    hr=D3D11CreateDevice((IDXGIAdapter*)ad,D3D_DRIVER_TYPE_UNKNOWN,NULL,0,NULL,0,D3D11_SDK_VERSION,&dev,&fl,&ctx);
    printf("D3D11CreateDevice hr=0x%08lx fl=0x%x\n",(unsigned long)hr,fl);
    IDXGIOutput1 *out1=NULL;
    if(out) hr=IDXGIOutput_QueryInterface(out,&IID_IDXGIOutput1,(void**)&out1);
    printf("QI IDXGIOutput1 hr=0x%08lx\n",(unsigned long)hr);
    IDXGIOutputDuplication *dup=NULL;
    if(out1&&dev) hr=IDXGIOutput1_DuplicateOutput(out1,(IUnknown*)dev,&dup);
    printf("DuplicateOutput hr=0x%08lx dup=%p\n",(unsigned long)hr,(void*)dup);
    if(dup){ DXGI_OUTDUPL_DESC dd; IDXGIOutputDuplication_GetDesc(dup,&dd);
        printf("dup desc %ux%u format=%d\n",dd.ModeDesc.Width,dd.ModeDesc.Height,dd.ModeDesc.Format); }

    /* WGC activation factory */
    HMODULE combase=LoadLibraryA("combase.dll");
    printf("combase=%p\n",(void*)combase);
    if(combase){
        PFN_RoInitialize pInit=(PFN_RoInitialize)GetProcAddress(combase,"RoInitialize");
        PFN_WindowsCreateString pCreate=(PFN_WindowsCreateString)GetProcAddress(combase,"WindowsCreateString");
        PFN_RoGetActivationFactory pFactory=(PFN_RoGetActivationFactory)GetProcAddress(combase,"RoGetActivationFactory");
        printf("RoInitialize=%p WindowsCreateString=%p RoGetActivationFactory=%p\n",(void*)pInit,(void*)pCreate,(void*)pFactory);
        if(pInit) printf("RoInitialize hr=0x%08lx\n",(unsigned long)pInit(1));
        if(pCreate&&pFactory){
            const wchar_t *name=L"Windows.Graphics.Capture.GraphicsCaptureItem";
            void *hs=NULL;
            hr=pCreate(name,(UINT32)wcslen(name),&hs);
            printf("WindowsCreateString hr=0x%08lx\n",(unsigned long)hr);
            static const IID IID_IInspectable={0xAF86E2E0,0xB12D,0x4C6A,{0x9C,0x5A,0xD7,0xAA,0x65,0x10,0x1E,0x90}};
            void *factory=NULL;
            hr=pFactory(hs,&IID_IInspectable,&factory);
            printf("RoGetActivationFactory GraphicsCaptureItem hr=0x%08lx factory=%p\n",(unsigned long)hr,factory);
        }
    }


    /* GDI fallback capture of the desktop */
    {
        HDC screen=GetDC(NULL);
        int w=GetSystemMetrics(SM_CXSCREEN), h=GetSystemMetrics(SM_CYSCREEN);
        HDC mem=CreateCompatibleDC(screen);
        HBITMAP bmp=CreateCompatibleBitmap(screen,w,h);
        SelectObject(mem,bmp);
        BOOL ok=BitBlt(mem,0,0,w,h,screen,0,0,SRCCOPY);
        /* sample centre pixel */
        COLORREF px=GetPixel(mem,w/2,h/2);
        printf("GDI BitBlt ok=%d size=%dx%d centre=0x%06lx\n",ok,w,h,(unsigned long)px);
        DeleteObject(bmp); DeleteDC(mem); ReleaseDC(NULL,screen);
    }

    /* Media Foundation MPEG4 sink creation */
    hr=MFStartup(MF_VERSION,0);
    printf("MFStartup hr=0x%08lx\n",(unsigned long)hr);
    IMFByteStream *bs=NULL;
    hr=MFCreateFile(MF_ACCESSMODE_READWRITE,MF_OPENMODE_DELETE_IF_EXIST,MF_FILEFLAGS_NONE,L"probe-mux.mp4",&bs);
    printf("MFCreateFile hr=0x%08lx\n",(unsigned long)hr);
    IMFMediaType *vt=NULL,*at=NULL;
    MFCreateMediaType(&vt); MFCreateMediaType(&at);
    IMFMediaType_SetGUID(vt,&MF_MT_MAJOR_TYPE,&MFMediaType_Video);
    IMFMediaType_SetGUID(vt,&MF_MT_SUBTYPE,&MFVideoFormat_H264);
    IMFMediaType_SetUINT64(vt,&MF_MT_FRAME_SIZE,((UINT64)640<<32)|360);
    IMFMediaType_SetUINT64(vt,&MF_MT_FRAME_RATE,((UINT64)30<<32)|1);
    IMFMediaType_SetGUID(at,&MF_MT_MAJOR_TYPE,&MFMediaType_Audio);
    IMFMediaType_SetGUID(at,&MF_MT_SUBTYPE,&MFAudioFormat_AAC);
    IMFMediaType_SetUINT32(at,&MF_MT_AUDIO_SAMPLES_PER_SECOND,48000);
    IMFMediaType_SetUINT32(at,&MF_MT_AUDIO_NUM_CHANNELS,2);
    IMFMediaSink *sink=NULL;
    if(bs) hr=MFCreateMPEG4MediaSink(bs,vt,at,&sink);
    printf("MFCreateMPEG4MediaSink hr=0x%08lx sink=%p\n",(unsigned long)hr,(void*)sink);
    if(sink){ DWORD count=0; hr=IMFMediaSink_GetStreamSinkCount(sink,&count);
        printf("GetStreamSinkCount hr=0x%08lx count=%lu\n",(unsigned long)hr,(unsigned long)count); }
    MFShutdown();
    printf("PROBE_DONE\n");
    return 0;
}
