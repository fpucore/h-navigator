#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define SCRIPT_RELATIVE "/.hwm/scripts/h_dos"

int main(int argc, char *argv[])
{
    const char *home = getenv("HOME");
    (void)argc;
    char script_path[4096];
    int length;

    if (home == NULL || home[0] == '\0') {
        fprintf(stderr, "H-DOS: HOME environment variable is not set.\n");
        return EXIT_FAILURE;
    }

    length = snprintf(script_path, sizeof(script_path), "%s%s", home,
                      SCRIPT_RELATIVE);
    if (length < 0 || (size_t)length >= sizeof(script_path)) {
        fprintf(stderr, "H-DOS: interpreter path is too long.\n");
        return EXIT_FAILURE;
    }

    argv[0] = script_path;
    execv(script_path, argv);

    fprintf(stderr, "H-DOS: unable to launch profile interpreter '%s': ",
            script_path);
    perror(NULL);
    return EXIT_FAILURE;
}
