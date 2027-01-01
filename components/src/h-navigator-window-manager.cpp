/*
 * H Navigator Window Manager
 * Safe-C implementation (C++)
 *
 * Copyright (c) 2026-2027  Harmonious Platform Systems
 * https://www.freedompublishersunion.net
 *
 * Copyright (c) 2026       Chris McGimpsey-Jones <chrisjones.unixmen@gmail.com>
 * Copyright (c) 2026       Chad Smith <chadsmith.software@gmail.com>
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */


#include <X11/Xatom.h>
#include <X11/Xlib.h>

#include <cerrno>
#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <signal.h>
#include <unistd.h>

static constexpr std::string_view WINDOW_TITLE =
    "H Navigator [!CRACKED by cipheranarchist!]. "
    "Version 7.0.0 (Service Pack 1), built on Brave Origin. "
    "[Patched with Singleton Jailbreak]";

/* X11 calls: the only unchecked code. Each copies what X11 returns into an
   owning type and frees the X11 buffer before returning. */

__unsafe static std::vector<Window> query_children(Display* display, Window parent) {
    Window root_return = None, parent_return = None;
    Window* children = nullptr;
    unsigned int count = 0;
    std::vector<Window> out;
    if (XQueryTree(display, parent, &root_return, &parent_return, &children, &count)) {
        out.assign(children, children + count);
        if (children != nullptr)
            XFree(children);
    }
    return out;
}

/* X11 window PID verification */
__unsafe static std::optional<unsigned long> window_pid(Display* display, Window window, Atom pid_atom) {
    Atom type = None; int format = 0; unsigned long items = 0, after = 0;
    unsigned char* prop = nullptr;
    std::optional<unsigned long> pid;
    if (XGetWindowProperty(display, window, pid_atom, 0, 1, False, XA_CARDINAL, &type, &format,
                           &items, &after, &prop) == Success &&
        type == XA_CARDINAL && format == 32 && items == 1 && prop != nullptr)
        pid = *reinterpret_cast<unsigned long*>(prop);
    if (prop != nullptr)
        XFree(prop);
    return pid;
}

/* X11 window title retrieval */
__unsafe static std::string window_name(Display* display, Window window, Atom name, Atom utf8) {
    Atom type = None; int format = 0; unsigned long items = 0, after = 0;
    unsigned char* prop = nullptr;
    std::string out;
    if (XGetWindowProperty(display, window, name, 0, 256, False, utf8, &type, &format, &items,
                           &after, &prop) == Success && prop != nullptr) {
        out.assign(reinterpret_cast<const char*>(prop), items);
        XFree(prop);
    }
    return out;
}

/* Window title enforcement */
__unsafe static void set_title(Display* display, Window window, Atom name, Atom utf8, std::string_view title) {
    std::string t(title);
    // Legacy window title
    XStoreName(display, window, t.c_str());

    // Modern EWMH UTF-8 window title
    XChangeProperty(display, window, name, utf8, 8, PropModeReplace,
                    reinterpret_cast<const unsigned char*>(t.data()), static_cast<int>(t.size()));
}

__unsafe static Atom atom(Display* display, std::string_view name) {
    std::string n(name);
    return XInternAtom(display, n.c_str(), False);
}

/* Recursive X11 window discovery */
static void collect_windows(Display* display, Window parent, Atom pid_atom,
                            unsigned long target_pid, std::vector<Window>& windows) {
    if (window_pid(display, parent, pid_atom) == target_pid)
        windows.push_back(parent);
    for (Window child : query_children(display, parent))
        collect_windows(display, child, pid_atom, target_pid, windows);
}

/* Window title enforcement */
static void update_titles(Display* display, Window root, unsigned long target_pid) {
    Atom pid_atom = atom(display, "_NET_WM_PID");
    Atom net_wm_name = atom(display, "_NET_WM_NAME");
    Atom utf8_string = atom(display, "UTF8_STRING");
    std::vector<Window> windows;
    collect_windows(display, root, pid_atom, target_pid, windows);
    for (Window window : windows) {
        const std::string current_name = window_name(display, window, net_wm_name, utf8_string);

        /* 'thisissafe' crack helper */
        if (current_name.find("Privacy error") != std::string::npos)
            continue;

        /* Brave version page (brave:version) interceptor */
        if (current_name.find("About Version") != std::string::npos)
            continue;

        set_title(display, window, net_wm_name, utf8_string, WINDOW_TITLE);
    }
}

/* PID arg parser */
static std::optional<pid_t> parse_pid(std::string_view arg) {
    if (arg.empty() || arg.size() > 9)
        return std::nullopt;
    long value = 0;
    for (char c : arg) {
        if (c < '0' || c > '9')
            return std::nullopt;
        value = value * 10 + (c - '0');
    }
    if (value <= 0)
        return std::nullopt;
    return static_cast<pid_t>(value);
}

/* Non-fatal X11 error handler */
__unsafe static int x11_error_handler(Display*, XErrorEvent*) { return 0; }

__unsafe static bool process_alive(pid_t pid) { return kill(pid, 0) == 0 || errno == EPERM; }

/* Native runtime supervisor */
__unsafe static void run_manager(pid_t brave_pid) {
    Display* display = XOpenDisplay(nullptr);
    if (display == nullptr) {
        std::printf("Cannot connect to X11 display.\n");
        return;
    }
    XSetErrorHandler(x11_error_handler);
    std::printf("H Navigator Window Manager active. PID: %ld\n", static_cast<long>(brave_pid));
    Window root = DefaultRootWindow(display);
    while (process_alive(brave_pid)) {
        update_titles(display, root, static_cast<unsigned long>(brave_pid));
        XFlush(display);
        sleep(2);
    }
    XCloseDisplay(display);
    std::printf("H Navigator Window Manager stopped.\n");
}

/* Entry point */
int main(int argc, char** argv) {
    std::optional<pid_t> pid;
    if (argc == 2)
        pid = parse_pid(argv[1]);
    if (!pid) {
        std::printf("Usage: h-navigator-window-manager PID\n");
        return 1;
    }
    run_manager(*pid);
    return 0;
}
