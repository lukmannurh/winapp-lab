/* Ditulis tangan dari include/httprequest.idl Wine 12.0-rc2 (widl tidak ada). */
#ifndef __HTTPPREQUEST_H__
#define __HTTPPREQUEST_H__
#include <objbase.h>
#include <oaidl.h>
#include "httprequestid.h"

typedef LONG HTTPREQUEST_PROXY_SETTING;
#define HTTPREQUEST_PROXYSETTING_DEFAULT 0
#define HTTPREQUEST_PROXYSETTING_PRECONFIG 0
#define HTTPREQUEST_PROXYSETTING_DIRECT 1
#define HTTPREQUEST_PROXYSETTING_PROXY 2
typedef LONG HTTPREQUEST_SETCREDENTIALS_FLAGS;
#define HTTPREQUEST_SETCREDENTIALS_FOR_SERVER 0
#define HTTPREQUEST_SETCREDENTIALS_FOR_PROXY 1

typedef enum WinHttpRequestOption {
    WinHttpRequestOption_UserAgentString,
    WinHttpRequestOption_URL,
    WinHttpRequestOption_URLCodePage,
    WinHttpRequestOption_EscapePercentInURL,
    WinHttpRequestOption_SslErrorIgnoreFlags,
    WinHttpRequestOption_SelectCertificate,
    WinHttpRequestOption_EnableRedirects,
    WinHttpRequestOption_UrlEscapeDisable,
    WinHttpRequestOption_UrlEscapeDisableQuery,
    WinHttpRequestOption_SecureProtocols,
    WinHttpRequestOption_EnableTracing,
    WinHttpRequestOption_RevertImpersonationOverSsl,
    WinHttpRequestOption_EnableHttpsToHttpRedirects,
    WinHttpRequestOption_EnablePassportAuthentication,
    WinHttpRequestOption_MaxAutomaticRedirects,
    WinHttpRequestOption_MaxResponseHeaderSize,
    WinHttpRequestOption_MaxResponseDrainSize,
    WinHttpRequestOption_EnableHttp1_1,
    WinHttpRequestOption_EnableCertificateRevocationCheck,
    WinHttpRequestOption_RejectUserpwd
} WinHttpRequestOption;

typedef enum WinHttpRequestAutoLogonPolicy {
    AutoLogonPolicy_Always,
    AutoLogonPolicy_OnlyIfBypassProxy,
    AutoLogonPolicy_Never
} WinHttpRequestAutoLogonPolicy;

DEFINE_GUID(IID_IWinHttpRequest, 0x016fe2ec,0xb2c8,0x45f8,0xb2,0x3b,0x39,0xe5,0x3a,0x75,0x39,0x6b);
DEFINE_GUID(CLSID_WinHttpRequest, 0x2087c2f4,0x2cef,0x4953,0xa8,0xab,0x66,0x77,0x9b,0x67,0x04,0x95);

typedef struct IWinHttpRequest IWinHttpRequest;
typedef struct IWinHttpRequestVtbl {
    HRESULT (WINAPI *QueryInterface)(IWinHttpRequest*, REFIID, void**);
    ULONG (WINAPI *AddRef)(IWinHttpRequest*);
    ULONG (WINAPI *Release)(IWinHttpRequest*);
    HRESULT (WINAPI *GetTypeInfoCount)(IWinHttpRequest*, UINT*);
    HRESULT (WINAPI *GetTypeInfo)(IWinHttpRequest*, UINT, LCID, ITypeInfo**);
    HRESULT (WINAPI *GetIDsOfNames)(IWinHttpRequest*, REFIID, LPOLESTR*, UINT, LCID, DISPID*);
    HRESULT (WINAPI *Invoke)(IWinHttpRequest*, DISPID, REFIID, LCID, WORD, DISPPARAMS*, VARIANT*, EXCEPINFO*, UINT*);
    HRESULT (WINAPI *SetProxy)(IWinHttpRequest*, HTTPREQUEST_PROXY_SETTING, VARIANT, VARIANT);
    HRESULT (WINAPI *SetCredentials)(IWinHttpRequest*, BSTR, BSTR, HTTPREQUEST_SETCREDENTIALS_FLAGS);
    HRESULT (WINAPI *Open)(IWinHttpRequest*, BSTR, BSTR, VARIANT);
    HRESULT (WINAPI *SetRequestHeader)(IWinHttpRequest*, BSTR, BSTR);
    HRESULT (WINAPI *GetResponseHeader)(IWinHttpRequest*, BSTR, BSTR*);
    HRESULT (WINAPI *GetAllResponseHeaders)(IWinHttpRequest*, BSTR*);
    HRESULT (WINAPI *Send)(IWinHttpRequest*, VARIANT);
    HRESULT (WINAPI *get_Status)(IWinHttpRequest*, LONG*);
    HRESULT (WINAPI *get_StatusText)(IWinHttpRequest*, BSTR*);
    HRESULT (WINAPI *get_ResponseText)(IWinHttpRequest*, BSTR*);
    HRESULT (WINAPI *get_ResponseBody)(IWinHttpRequest*, VARIANT*);
    HRESULT (WINAPI *get_ResponseStream)(IWinHttpRequest*, VARIANT*);
    HRESULT (WINAPI *get_Option)(IWinHttpRequest*, WinHttpRequestOption, VARIANT*);
    HRESULT (WINAPI *put_Option)(IWinHttpRequest*, WinHttpRequestOption, VARIANT);
    HRESULT (WINAPI *WaitForResponse)(IWinHttpRequest*, VARIANT, VARIANT_BOOL*);
    HRESULT (WINAPI *Abort)(IWinHttpRequest*);
    HRESULT (WINAPI *SetTimeouts)(IWinHttpRequest*, LONG, LONG, LONG, LONG);
    HRESULT (WINAPI *SetClientCertificate)(IWinHttpRequest*, BSTR);
    HRESULT (WINAPI *SetAutoLogonPolicy)(IWinHttpRequest*, WinHttpRequestAutoLogonPolicy);
} IWinHttpRequestVtbl;
struct IWinHttpRequest { const IWinHttpRequestVtbl *lpVtbl; };
#endif
DEFINE_GUID(LIBID_WinHttp, 0x662901fc,0x6951,0x4854,0x9e,0xb2,0xd9,0xa2,0x57,0x0f,0x2b,0x2e);
#ifdef COBJMACROS
#define IWinHttpRequest_AddRef(p) (p)->lpVtbl->AddRef(p)
#define IWinHttpRequest_Release(p) (p)->lpVtbl->Release(p)
#define IWinHttpRequest_get_Option(p,a,b) (p)->lpVtbl->get_Option(p,a,b)
#define IWinHttpRequest_put_Option(p,a,b) (p)->lpVtbl->put_Option(p,a,b)
#endif
