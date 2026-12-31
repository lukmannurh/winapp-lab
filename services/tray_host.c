/* Tray host XEmbed minimal untuk uji Wine.
   Mengklaim _NET_SYSTEM_TRAY_S0, menampung ikon, menerima balloon
   SYSTEM_TRAY_BEGIN_MESSAGE, meneruskan teks ke daemon notifikasi
   lewat notify-send dan menggambar bubble sendiri. Log ke berkas
   dari argumen pertama. */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static Display *dpy;
static Window root, tray, bubble;
static Atom a_tray_sel, a_tray_opcode, a_tray_msg, a_manager, a_orientation;
static FILE *logf;
static char msgbuf[4096];
static int msglen, msggot, msgid;
static char bubble_text[4096];

static void draw_bubble(void) {
    GC gc = XCreateGC(dpy, bubble, 0, NULL);
    XSetForeground(dpy, gc, 0x1f4e79);
    XFillRectangle(dpy, bubble, gc, 0, 0, 420, 90);
    XSetForeground(dpy, gc, 0xffffff);
    XDrawRectangle(dpy, bubble, gc, 0, 0, 419, 89);
    char tmp[4096];
    strncpy(tmp, bubble_text, sizeof(tmp) - 1);
    tmp[sizeof(tmp) - 1] = 0;
    int y = 24;
    char *save = NULL;
    for (char *line = strtok_r(tmp, "\n", &save); line && y < 85;
         line = strtok_r(NULL, "\n", &save)) {
        XDrawString(dpy, bubble, gc, 12, y, line, strlen(line));
        y += 18;
    }
    XFreeGC(dpy, gc);
    XFlush(dpy);
}

static void show_message(void) {
    msgbuf[msggot] = 0;
    fprintf(logf, "BALLOON id=%d len=%d text=%s\n", msgid, msggot, msgbuf);
    fflush(logf);
    strncpy(bubble_text, msgbuf, sizeof(bubble_text) - 1);
    XMapRaised(dpy, bubble);
    draw_bubble();
    /* teruskan ke daemon notifikasi freedesktop */
    char cmd[8192];
    char esc[4096];
    int j = 0;
    for (int i = 0; msgbuf[i] && j < 4000; i++) {
        if (msgbuf[i] == '\'') { memcpy(esc + j, "'\\''", 4); j += 4; }
        else if (msgbuf[i] == '\n') esc[j++] = ' ';
        else esc[j++] = msgbuf[i];
    }
    esc[j] = 0;
    snprintf(cmd, sizeof(cmd), "notify-send 'Luke Capture' '%s' &", esc);
    (void)system(cmd);
}

int main(int argc, char **argv) {
    logf = fopen(argc > 1 ? argv[1] : "/tmp/tray_host.log", "a");
    dpy = XOpenDisplay(NULL);
    if (!dpy) return 1;
    int screen = DefaultScreen(dpy);
    root = RootWindow(dpy, screen);
    tray = XCreateSimpleWindow(dpy, root, 1100, 0, 200, 28, 0, 0, 0x202020);
    bubble = XCreateSimpleWindow(dpy, root, 920, 40, 420, 90, 0, 0, 0x1f4e79);
    XSelectInput(dpy, tray, StructureNotifyMask | ExposureMask);
    XSelectInput(dpy, bubble, ExposureMask);
    char selname[64];
    snprintf(selname, sizeof(selname), "_NET_SYSTEM_TRAY_S%d", screen);
    a_tray_sel = XInternAtom(dpy, selname, False);
    a_tray_opcode = XInternAtom(dpy, "_NET_SYSTEM_TRAY_OPCODE", False);
    a_tray_msg = XInternAtom(dpy, "_NET_SYSTEM_TRAY_MESSAGE_DATA", False);
    a_manager = XInternAtom(dpy, "MANAGER", False);
    a_orientation = XInternAtom(dpy, "_NET_SYSTEM_TRAY_ORIENTATION", False);
    long orient = 0;
    XChangeProperty(dpy, tray, a_orientation, XA_CARDINAL, 32,
                    PropModeReplace, (unsigned char *)&orient, 1);
    XSetSelectionOwner(dpy, a_tray_sel, tray, CurrentTime);
    if (XGetSelectionOwner(dpy, a_tray_sel) != tray) {
        fprintf(logf, "FAIL selection owner\n"); fflush(logf);
        return 2;
    }
    XMapWindow(dpy, tray);
    XEvent ev;
    memset(&ev, 0, sizeof(ev));
    ev.xclient.type = ClientMessage;
    ev.xclient.window = root;
    ev.xclient.message_type = a_manager;
    ev.xclient.format = 32;
    ev.xclient.data.l[0] = CurrentTime;
    ev.xclient.data.l[1] = a_tray_sel;
    ev.xclient.data.l[2] = tray;
    XSendEvent(dpy, root, False, StructureNotifyMask, &ev);
    XFlush(dpy);
    fprintf(logf, "READY tray=%lu\n", tray);
    fflush(logf);
    int icons = 0;
    for (;;) {
        XNextEvent(dpy, &ev);
        if (ev.type == ClientMessage && ev.xclient.message_type == a_tray_opcode) {
            long opcode = ev.xclient.data.l[1];
            if (opcode == 0) { /* dock */
                Window icon = ev.xclient.data.l[2];
                fprintf(logf, "DOCK icon=%lu\n", icon); fflush(logf);
                XReparentWindow(dpy, icon, tray, 4 + icons * 28, 2);
                XResizeWindow(dpy, icon, 24, 24);
                XMapWindow(dpy, icon);
                icons++;
                XFlush(dpy);
            } else if (opcode == 1) { /* begin message */
                msglen = ev.xclient.data.l[3];
                msgid = ev.xclient.data.l[4];
                msggot = 0;
                fprintf(logf, "BEGIN id=%d len=%d\n", msgid, msglen); fflush(logf);
                if (msglen == 0) show_message();
            } else if (opcode == 2) {
                fprintf(logf, "CANCEL\n"); fflush(logf);
                XUnmapWindow(dpy, bubble);
            }
        } else if (ev.type == ClientMessage &&
                   ev.xclient.message_type == a_tray_msg) {
            int n = msglen - msggot;
            if (n > 20) n = 20;
            if (n > 0) {
                memcpy(msgbuf + msggot, ev.xclient.data.b, n);
                msggot += n;
            }
            if (msggot >= msglen) show_message();
        } else if (ev.type == Expose && ev.xexpose.window == bubble) {
            draw_bubble();
        }
    }
    return 0;
}
