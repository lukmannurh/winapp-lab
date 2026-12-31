#include <windows.h>
/* jsproxy PAC tidak dipakai jalur AUTOMATIC->default proxy; stub jujur gagal. */
BOOL WINAPI InternetInitializeAutoProxyDll(DWORD a, LPSTR b, LPSTR c, void *d, void *e){(void)a;(void)b;(void)c;(void)d;(void)e;return FALSE;}
BOOL WINAPI InternetGetProxyInfo(LPCSTR a,DWORD b,LPSTR c,DWORD d,LPSTR *e,LPDWORD f){(void)a;(void)b;(void)c;(void)d;(void)e;(void)f;return FALSE;}
BOOL WINAPI InternetDeInitializeAutoProxyDll(LPSTR a,DWORD b){(void)a;(void)b;return TRUE;}
USHORT WINAPI RtlUshortByteSwap(USHORT v){return (USHORT)((v<<8)|(v>>8));}
ULONG WINAPI RtlUlongByteSwap(ULONG v){return __builtin_bswap32(v);}
ULONGLONG WINAPI RtlUlonglongByteSwap(ULONGLONG v){return __builtin_bswap64(v);}
