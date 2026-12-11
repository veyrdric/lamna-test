#define _GNU_SOURCE
#include <fcntl.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

#include "xdg-shell-client-protocol.h"
#include "wlr-layer-shell-unstable-v1-client-protocol.h"

#define MAX_OUTS 8

typedef struct {
    struct wl_buffer *buf;
    uint32_t *data;
    size_t size;
    int busy;
} ShmBuf;

typedef struct {
    struct wl_output *output;
    struct wl_surface *surface;
    struct zwlr_layer_surface_v1 *layer_surface;
    uint32_t width;
    uint32_t height;
    int configured;
    int closed;
    ShmBuf bufs[2];
    int cur_buf;
} BgOut;

static struct wl_display *g_display = NULL;
static struct wl_registry *g_registry = NULL;
static struct wl_compositor *g_compositor = NULL;
static struct wl_shm *g_shm = NULL;
static struct zwlr_layer_shell_v1 *g_layer_shell = NULL;
static BgOut g_outs[MAX_OUTS];
static int g_num_outs = 0;

static void buf_release(void *data, struct wl_buffer *wl_buffer) {
    (void)wl_buffer;
    ShmBuf *b = (ShmBuf *)data;
    b->busy = 0;
}

static const struct wl_buffer_listener buf_listener = {
    .release = buf_release,
};

static void free_shmbuf(ShmBuf *b) {
    if (b->buf) {
        wl_buffer_destroy(b->buf);
        b->buf = NULL;
    }
    if (b->data && b->data != MAP_FAILED) {
        munmap(b->data, b->size);
        b->data = NULL;
    }
    b->size = 0;
    b->busy = 0;
}

static int ensure_shmbuf(ShmBuf *b, uint32_t w, uint32_t h) {
    size_t stride = (size_t)w * 4;
    size_t need = stride * (size_t)h;
    if (b->buf && b->size == need) {
        return 0;
    }
    free_shmbuf(b);
    int fd = memfd_create("lamna-ascii-shm", MFD_CLOEXEC);
    if (fd < 0) return -1;
    if (ftruncate(fd, (off_t)need) < 0) {
        close(fd);
        return -1;
    }
    void *ptr = mmap(NULL, need, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (ptr == MAP_FAILED) {
        close(fd);
        return -1;
    }
    struct wl_shm_pool *pool = wl_shm_create_pool(g_shm, fd, (int32_t)need);
    b->buf = wl_shm_pool_create_buffer(pool, 0, (int32_t)w, (int32_t)h, (int32_t)stride, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
    if (!b->buf) {
        munmap(ptr, need);
        return -1;
    }
    wl_buffer_add_listener(b->buf, &buf_listener, b);
    b->data = (uint32_t *)ptr;
    b->size = need;
    b->busy = 0;
    return 0;
}

static void layer_configure(void *data, struct zwlr_layer_surface_v1 *ls, uint32_t serial, uint32_t w, uint32_t h) {
    BgOut *o = (BgOut *)data;
    zwlr_layer_surface_v1_ack_configure(ls, serial);
    if (w > 0 && h > 0) {
        if (o->width != w || o->height != h) {
            free_shmbuf(&o->bufs[0]);
            free_shmbuf(&o->bufs[1]);
        }
        o->width = w;
        o->height = h;
    } else if (o->width == 0) {
        o->width = 1920;
        o->height = 1080;
    }
    o->configured = 1;
}

static void layer_closed(void *data, struct zwlr_layer_surface_v1 *ls) {
    (void)ls;
    BgOut *o = (BgOut *)data;
    o->closed = 1;
}

static const struct zwlr_layer_surface_v1_listener layer_listener = {
    .configure = layer_configure,
    .closed = layer_closed,
};

static void setup_out_surface(BgOut *o) {
    if (!g_compositor || !g_layer_shell || o->surface) return;
    o->surface = wl_compositor_create_surface(g_compositor);
    o->layer_surface = zwlr_layer_shell_v1_get_layer_surface(
        g_layer_shell, o->surface, o->output,
        ZWLR_LAYER_SHELL_V1_LAYER_BACKGROUND, "wallpaper"
    );
    zwlr_layer_surface_v1_set_size(o->layer_surface, 0, 0);
    zwlr_layer_surface_v1_set_anchor(
        o->layer_surface,
        ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP |
        ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM |
        ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT |
        ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT
    );
    zwlr_layer_surface_v1_set_exclusive_zone(o->layer_surface, -1);
    zwlr_layer_surface_v1_set_keyboard_interactivity(o->layer_surface, 0);
    zwlr_layer_surface_v1_add_listener(o->layer_surface, &layer_listener, o);
    wl_surface_commit(o->surface);
}

static void reg_global(void *data, struct wl_registry *reg, uint32_t name, const char *iface, uint32_t ver) {
    (void)data;
    if (strcmp(iface, wl_compositor_interface.name) == 0) {
        g_compositor = wl_registry_bind(reg, name, &wl_compositor_interface, ver < 4 ? ver : 4);
    } else if (strcmp(iface, wl_shm_interface.name) == 0) {
        g_shm = wl_registry_bind(reg, name, &wl_shm_interface, 1);
    } else if (strcmp(iface, zwlr_layer_shell_v1_interface.name) == 0) {
        g_layer_shell = wl_registry_bind(reg, name, &zwlr_layer_shell_v1_interface, ver < 4 ? ver : 4);
    } else if (strcmp(iface, wl_output_interface.name) == 0 && g_num_outs < MAX_OUTS) {
        memset(&g_outs[g_num_outs], 0, sizeof(BgOut));
        g_outs[g_num_outs].output = wl_registry_bind(reg, name, &wl_output_interface, 1);
        g_num_outs++;
    }
}

static void reg_remove(void *data, struct wl_registry *reg, uint32_t name) {
    (void)data; (void)reg; (void)name;
}

static const struct wl_registry_listener reg_listener = {
    .global = reg_global,
    .global_remove = reg_remove,
};

int lamna_wl_init(uint32_t *out_max_w, uint32_t *out_max_h) {
    g_display = wl_display_connect(NULL);
    if (!g_display) return -1;
    g_registry = wl_display_get_registry(g_display);
    wl_registry_add_listener(g_registry, &reg_listener, NULL);
    wl_display_roundtrip(g_display);
    if (!g_compositor || !g_shm || !g_layer_shell) return -2;

    for (int i = 0; i < g_num_outs; i++) {
        setup_out_surface(&g_outs[i]);
    }
    wl_display_roundtrip(g_display);
    wl_display_roundtrip(g_display);

    uint32_t mw = 1920, mh = 1080;
    for (int i = 0; i < g_num_outs; i++) {
        if (g_outs[i].width > mw) mw = g_outs[i].width;
        if (g_outs[i].height > mh) mh = g_outs[i].height;
    }
    if (out_max_w) *out_max_w = mw;
    if (out_max_h) *out_max_h = mh;
    return g_num_outs;
}

int lamna_wl_pump(void) {
    if (!g_display) return -1;
    while (wl_display_prepare_read(g_display) != 0) {
        if (wl_display_dispatch_pending(g_display) < 0) return -1;
    }
    wl_display_flush(g_display);
    struct pollfd pfd = { .fd = wl_display_get_fd(g_display), .events = POLLIN, .revents = 0 };
    if (poll(&pfd, 1, 0) > 0 && (pfd.revents & POLLIN)) {
        if (wl_display_read_events(g_display) < 0) return -1;
        if (wl_display_dispatch_pending(g_display) < 0) return -1;
    } else {
        wl_display_cancel_read(g_display);
    }
    return 0;
}

int lamna_wl_present(const uint32_t *src_xrgb, uint32_t src_w, uint32_t src_h) {
    if (lamna_wl_pump() < 0) return -1;
    for (int i = 0; i < g_num_outs; i++) {
        BgOut *o = &g_outs[i];
        if (!o->configured || o->closed || o->width == 0 || o->height == 0) continue;

        int bi = o->cur_buf;
        if (o->bufs[bi].busy) {
            bi = 1 - bi;
            if (o->bufs[bi].busy) continue; // compositor behind, drop cleanly without tearing
        }
        o->cur_buf = 1 - bi;
        ShmBuf *b = &o->bufs[bi];
        if (ensure_shmbuf(b, o->width, o->height) < 0) continue;

        uint32_t dw = o->width;
        uint32_t dh = o->height;
        if (dw == src_w && dh == src_h) {
            memcpy(b->data, src_xrgb, (size_t)dw * dh * 4);
        } else {
            // Fast integer nearest/center-crop blit when secondary monitor differs in size
            for (uint32_t y = 0; y < dh; y++) {
                uint32_t sy = (y * src_h) / dh;
                const uint32_t *srow = src_xrgb + (size_t)sy * src_w;
                uint32_t *drow = b->data + (size_t)y * dw;
                for (uint32_t x = 0; x < dw; x++) {
                    drow[x] = srow[(x * src_w) / dw];
                }
            }
        }

        b->busy = 1;
        wl_surface_attach(o->surface, b->buf, 0, 0);
        wl_surface_damage_buffer(o->surface, 0, 0, (int32_t)dw, (int32_t)dh);
        wl_surface_commit(o->surface);
    }
    wl_display_flush(g_display);
    return 0;
}
