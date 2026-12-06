
#include <X11/Xatom.h>
#include <X11/Xlib.h>

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

#include <cerrno>
#include <signal.h>
#include <unistd.h>

// ==================================================
// H Navigator Window Manager
// Safe C++ implementation
//
// Responsibility:
// Enforce the H Navigator title on Brave X11 windows.
//
// ==================================================

static constexpr const char* WINDOW_TITLE =
    "H Navigator [!CRACKED by cipheranarchist!]. "
    "Version 7.0.0 (Service Pack 1), built on Brave Origin. "
    "[Patched with Singleton Jailbreak]";


// ==================================================
// PID argument parser
// ==================================================

__unsafe pid_t parse_pid(int argc, char** argv) {

    if (argc != 2)
        return -1;

    char* end = nullptr;

    long value = std::strtol(argv[1], &end, 10);

    if (end == argv[1] || *end != '\0' || value <= 0)
        return -1;

    return static_cast<pid_t>(value);
}


// ==================================================
// X11 window PID verification
// ==================================================

__unsafe bool window_matches_pid(
    Display* display,
    Window window,
    Atom pid_atom,
    unsigned long target_pid
) {

    Atom actual_type;
    int actual_format;

    unsigned long item_count;
    unsigned long bytes_after;

    unsigned char* property = nullptr;

    int status = XGetWindowProperty(
        display,
        window,
        pid_atom,
        0,
        1,
        False,
        XA_CARDINAL,
        &actual_type,
        &actual_format,
        &item_count,
        &bytes_after,
        &property
    );

    bool matches = false;

    if (
        status == Success &&
        actual_type == XA_CARDINAL &&
        actual_format == 32 &&
        item_count == 1 &&
        property != nullptr
    ) {

        unsigned long window_pid = 0;

        std::memcpy(
            &window_pid,
            property,
            sizeof(window_pid)
        );

        matches = (window_pid == target_pid);
    }

    if (property != nullptr)
        XFree(property);

    return matches;
}


// ==================================================
// Recursive X11 window discovery
// ==================================================

__unsafe void collect_windows(
    Display* display,
    Window parent,
    Atom pid_atom,
    unsigned long target_pid,
    std::vector<Window>& windows
) {

    if (
        window_matches_pid(
            display,
            parent,
            pid_atom,
            target_pid
        )
    ) {
        windows.push_back(parent);
    }

    Window root_return;
    Window parent_return;

    Window* children = nullptr;

    unsigned int child_count = 0;

    if (
        !XQueryTree(
            display,
            parent,
            &root_return,
            &parent_return,
            &children,
            &child_count
        )
    ) {
        return;
    }

    for (
        unsigned int i = 0;
        i < child_count;
        ++i
    ) {

        collect_windows(
            display,
            children[i],
            pid_atom,
            target_pid,
            windows
        );
    }

    if (children != nullptr)
        XFree(children);
}


// ==================================================
// Window title enforcement
// ==================================================

__unsafe void update_titles(
    Display* display,
    unsigned long target_pid
) {

    Atom pid_atom = XInternAtom(
        display,
        "_NET_WM_PID",
        False
    );

    Atom net_wm_name = XInternAtom(
        display,
        "_NET_WM_NAME",
        False
    );

    Atom utf8_string = XInternAtom(
        display,
        "UTF8_STRING",
        False
    );

    Window root = DefaultRootWindow(display);

    std::vector<Window> windows;

    collect_windows(
        display,
        root,
        pid_atom,
        target_pid,
        windows
    );

    for (Window window : windows) {

        // Legacy window title
        XStoreName(
            display,
            window,
            WINDOW_TITLE
        );

        // Modern EWMH UTF-8 window title
        XChangeProperty(
            display,
            window,
            net_wm_name,
            utf8_string,
            8,
            PropModeReplace,
            reinterpret_cast<const unsigned char*>(WINDOW_TITLE),
            static_cast<int>(std::strlen(WINDOW_TITLE))
        );
    }

    if (!windows.empty())
        XFlush(display);
}

// ==================================================
// Native runtime supervisor
// ==================================================

__unsafe void run_manager(pid_t brave_pid) {

    Display* display = XOpenDisplay(nullptr);

    if (display == nullptr) {

        std::printf(
            "Cannot connect to X11 display.\n"
        );

        return;
    }

    std::printf(
        "H Navigator Window Manager active. PID: %ld\n",
        static_cast<long>(brave_pid)
    );

    while (
        kill(brave_pid, 0) == 0 ||
        errno == EPERM
    ) {

        update_titles(
            display,
            static_cast<unsigned long>(brave_pid)
        );

        sleep(2);
    }

    XCloseDisplay(display);

    std::printf(
        "H Navigator Window Manager stopped.\n"
    );
}


// ==================================================
// Entry point
// ==================================================

int main(int argc, char** argv) {

    pid_t brave_pid = parse_pid(argc, argv);

    if (brave_pid <= 0) {

        std::printf(
            "Usage: h-navigator-window-manager PID\n"
        );

        return 1;
    }

    run_manager(brave_pid);

    return 0;
}
