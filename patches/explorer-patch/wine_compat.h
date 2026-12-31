/* Local mingw build shims for Wine 12.0-rc2 explorer sources.
 * Wine's own build uses Wine headers; mingw headers lack a few Wine types. */
#ifndef DECLSPEC_EXPORT
#define DECLSPEC_EXPORT __declspec(dllimport)
#endif
#define WINE_UNIX_LIB 1
enum NONCLIENT_BUTTON_TYPE { NONCLIENT_BUTTON_CLOSE, NONCLIENT_BUTTON_MIN, NONCLIENT_BUTTON_MAX, NONCLIENT_BUTTON_HELP };
struct SCROLL_TRACKING_INFO { int dummy[16]; };
#define ProcessWineGrantAdminToken ((PROCESSINFOCLASS)1002)
#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define wcsicmp _wcsicmp
#define wcsnicmp _wcsnicmp
