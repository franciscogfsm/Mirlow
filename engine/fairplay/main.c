/*
 * mirlow-fairplay: answers AirPlay's FairPlay handshake for the Mirlow engine.
 *
 * A separate program. It reads one request per line on standard input and
 * writes one reply per line on standard output, in hex:
 *
 *   setup <16 bytes>       ->  <142 bytes>   (POST /fp-setup, first message)
 *   handshake <164 bytes>  ->  <32 bytes>    (POST /fp-setup, second message)
 *   decrypt <72 bytes>     ->  <16 bytes>    (the ekey from SETUP -> AES key)
 *
 * A request that fails gets the line "error". It ends at the end of input.
 *
 * Built from UxPlay's lib/fairplay_playfair.c (LGPL-2.1-or-later) and
 * lib/playfair/ (GPL-3.0), unmodified, at the UxPlay commit in
 * engine/UXPLAY_COMMIT. See scripts/engine/build-fairplay.sh.
 *
 * Copyright (C) 2026 Francisco Martins
 *
 * This program is free software: you can redistribute it and/or modify it
 * under the terms of the GNU General Public License as published by the Free
 * Software Foundation, either version 3 of the License, or (at your option)
 * any later version. It is distributed WITHOUT ANY WARRANTY; see the GNU
 * General Public License for more details: <https://www.gnu.org/licenses/>.
 */

#include <stdio.h>
#include <string.h>

#include "fairplay.h"

static int digit(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

/* Exactly n bytes of hex, nothing more. */
static int unhex(const char *text, unsigned char *out, size_t n) {
    if (strlen(text) != 2 * n) return -1;
    for (size_t i = 0; i < n; i++) {
        int high = digit(text[2 * i]), low = digit(text[2 * i + 1]);
        if (high < 0 || low < 0) return -1;
        out[i] = (unsigned char)(high << 4 | low);
    }
    return 0;
}

int main(void) {
    /* UxPlay's FairPlay code keeps the logger but never uses it. */
    fairplay_t *fp = fairplay_init(NULL);
    if (!fp) return 1;

    char line[1024];
    unsigned char in[164], out[142];
    while (fgets(line, sizeof line, stdin)) {
        line[strcspn(line, "\r\n")] = '\0';
        char *arg = strchr(line, ' ');
        size_t reply = 0;
        int result = -1;
        if (arg) {
            *arg++ = '\0';
            if (!strcmp(line, "setup") && !unhex(arg, in, 16)) {
                result = fairplay_setup(fp, in, out), reply = 142;
            } else if (!strcmp(line, "handshake") && !unhex(arg, in, 164)) {
                result = fairplay_handshake(fp, in, out), reply = 32;
            } else if (!strcmp(line, "decrypt") && !unhex(arg, in, 72)) {
                result = fairplay_decrypt(fp, in, out), reply = 16;
            }
        }
        if (result == 0) {
            for (size_t i = 0; i < reply; i++) printf("%02x", out[i]);
        } else {
            fputs("error", stdout);
        }
        putchar('\n');
        fflush(stdout);
    }
    fairplay_destroy(fp);
    return 0;
}
