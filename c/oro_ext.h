/* Oroboro Studio extension API 1, for extensions written in C.
 *
 * An extension is a WebAssembly module. It exports its memory and two functions:
 *
 *     void oro_init(void);                               once, when Studio loads it
 *     void oro_event(int kind, int a, int b, int c);     each event (ORO_EVENT_*)
 *
 * and calls the functions below, which Studio provides. Nothing else is available: no
 * files, no network, no libc unless you bring one. See docs/api.md.
 *
 * An extension with devices (its manifest's "devices", the "audio" permission) also exports,
 * for each device in a project an instance of the module of its own, on the audio thread:
 *
 *     int  oro_device_init(int device, double sample_rate, int max_frames);  0: ready
 *     void oro_device_process(int frames);               a block (or part of one)
 *     void oro_device_param(int id, double value);       optional: a parameter changed
 *     void oro_device_reset(void);                       optional: back to silence
 *     int  oro_device_latency(void);                     optional: frames it lags
 *     int  oro_device_rest(void);                        optional: 1 when it may sleep
 *
 * oro_init and oro_event are optional then. In oro_device_process read the block with
 * oro_audio_in and oro_events_in and write it with oro_audio_out (and, a note effect,
 * oro_event_out). Allocate nothing there: memory can't grow while a device plays.
 *
 * Build (clang with the wasm32 target, no libc):
 *
 *     clang --target=wasm32 -O2 -nostdlib -Wl,--no-entry -Wl,--export=oro_init \
 *           -Wl,--export=oro_event -o extension.wasm my_extension.c
 *
 * MIT licence (the SDK's LICENSE).
 */
#ifndef ORO_EXT_H
#define ORO_EXT_H

#define ORO_API 1

#define ORO_IMPORT(name) __attribute__((import_module("oro"), import_name(#name)))
#define ORO_EXPORT(name) __attribute__((export_name(#name)))

/* ---- events: oro_event's kind, and what a, b, c and the event's data are ---- */
#define ORO_EVENT_FRAME 1     /* a: milliseconds since the last frame */
#define ORO_EVENT_DRAW 2      /* a: view, b: width, c: height (points) */
#define ORO_EVENT_COMMAND 3   /* a: command */
#define ORO_EVENT_KEY 4       /* a: key (ORO_KEY_*), b: 1 down / 0 up, c: modifiers */
#define ORO_EVENT_TEXT 5      /* data: UTF-8 typed */
#define ORO_EVENT_POINTER 6   /* a: view, b: x, c: y */
#define ORO_EVENT_BUTTON 7    /* a: view, b: button (0 primary, 1 secondary, 2 middle), c: 1 down */
#define ORO_EVENT_SCROLL 8    /* a: view, b: sideways, c: up and down */
#define ORO_EVENT_MESSAGE 9   /* a: sender's number, b: length; data: the bytes */
#define ORO_EVENT_SESSION 10  /* the session changed: ask "session.info" */
#define ORO_EVENT_PROJECT 11  /* the project changed; a: 1 when it is another project */
#define ORO_EVENT_TRANSPORT 12 /* a: 1 playing; data: JSON {playing, beat, tempo} */
#define ORO_EVENT_REPLY 13    /* a: request, b: 1 ok; data: the result's text */
#define ORO_EVENT_SHOWN 14    /* a: view, b: 1 shown / 0 hidden */
#define ORO_EVENT_FOCUS 15    /* a: view, b: 1 it has the keyboard */
#define ORO_EVENT_CARD 16     /* a: card (ORO_CARD_BASE + its number), b: width, c: height;
                                 data: JSON {card, device, id, track, values, state, stopped} */

/* A device card's number in events (POINTER, BUTTON, SCROLL, CARD's a) is this and up. */
#define ORO_CARD_BASE (1 << 20)

/* ---- keys: letters and digits are their ASCII codes ('A'..'Z', '0'..'9') ---- */
#define ORO_KEY_SPACE 32
#define ORO_KEY_COMMA 44
#define ORO_KEY_MINUS 45
#define ORO_KEY_PERIOD 46
#define ORO_KEY_EQUALS 61
#define ORO_KEY_LEFT 256
#define ORO_KEY_RIGHT 257
#define ORO_KEY_UP 258
#define ORO_KEY_DOWN 259
#define ORO_KEY_ENTER 260
#define ORO_KEY_ESCAPE 261
#define ORO_KEY_TAB 262
#define ORO_KEY_BACKSPACE 263
#define ORO_KEY_SHIFT 264
#define ORO_KEY_CTRL 265
#define ORO_KEY_ALT 266
#define ORO_KEY_DELETE 267
#define ORO_KEY_HOME 268
#define ORO_KEY_END 269
#define ORO_KEY_PAGE_UP 270
#define ORO_KEY_PAGE_DOWN 271
#define ORO_KEY_F1 290 /* F12 is ORO_KEY_F1 + 11 */

#define ORO_MOD_SHIFT 1
#define ORO_MOD_CTRL 2
#define ORO_MOD_ALT 4
#define ORO_MOD_COMMAND 8

/* ---- drawing ---- */
#define ORO_ALIGN_LEFT 0
#define ORO_ALIGN_CENTER 1
#define ORO_ALIGN_RIGHT 2

/* Studio's colours, for oro_theme_color: a view then looks like Studio in any theme. */
#define ORO_COLOR_BACKGROUND 0
#define ORO_COLOR_PANEL 1
#define ORO_COLOR_RAISED 2
#define ORO_COLOR_LINE 3
#define ORO_COLOR_TEXT 4
#define ORO_COLOR_TEXT_DIM 5
#define ORO_COLOR_TEXT_FAINT 6
#define ORO_COLOR_ACCENT 7
#define ORO_COLOR_GOOD 8
#define ORO_COLOR_WARN 9
#define ORO_COLOR_BAD 10

/* ---- oro_session_send's result ---- */
#define ORO_SENT_OK 0
#define ORO_SENT_NO_SESSION (-1)
#define ORO_SENT_NOT_ALLOWED (-2)
#define ORO_SENT_TOO_BIG (-3)
#define ORO_SENT_TOO_MANY (-4)
#define ORO_MAX_MESSAGE 16384

/* A line for Studio's log. */
ORO_IMPORT(log) void oro_log(const char *text, int len);
/* A request as JSON, {"op": "...", ...}. Returns the answer's length; read it with oro_reply.
 * The answer is {"ok": ...} or {"error": "..."}. */
ORO_IMPORT(call) int oro_call(const char *json, int len);
ORO_IMPORT(reply) int oro_reply(char *out, int cap);
/* Copies the current event's data; returns its whole length. */
ORO_IMPORT(event_data) int oro_event_data(void *out, int cap);
/* Milliseconds since the extension started. */
ORO_IMPORT(now) double oro_now(void);
/* Bytes to the same extension on one person's Studio (their number) or on everyone's (-1). */
ORO_IMPORT(session_send) int oro_session_send(int to, const void *data, int len);
/* A file of the package's assets/ folder: its size (-1: none), and reading from it. */
ORO_IMPORT(asset_size) int oro_asset_size(const char *name, int name_len);
ORO_IMPORT(asset_read) int oro_asset_read(const char *name, int name_len, int offset, void *out, int n);
/* Drawing, during ORO_EVENT_DRAW only. Points from the view's top left; colours 0xRRGGBBAA. */
ORO_IMPORT(draw_rect) void oro_draw_rect(float x, float y, float w, float h, unsigned rgba, float radius, float stroke);
ORO_IMPORT(draw_line) void oro_draw_line(float x1, float y1, float x2, float y2, unsigned rgba, float width);
ORO_IMPORT(draw_text) void oro_draw_text(float x, float y, float size, unsigned rgba, int align, const char *text, int len);
ORO_IMPORT(draw_image) void oro_draw_image(float x, float y, float w, float h, const void *rgba8, int width, int height, int smooth);
ORO_IMPORT(theme_color) unsigned oro_theme_color(int index);
/* Studio's own knob for one of the device's parameters, in a card (ORO_EVENT_CARD) only. */
ORO_IMPORT(draw_knob) void oro_draw_knob(float x, float y, float w, float h, int param, const char *label, int len);

/* ---- devices, while they play (in oro_device_process) ---- */

/* A note or controller, as oro_events_in copies them (12 bytes, little-endian). */
typedef struct {
    unsigned frame;         /* its frame in the block */
    unsigned char kind;     /* ORO_NOTE_* */
    unsigned char channel;
    unsigned char key;      /* a note's key; a controller's number */
    unsigned char unused;
    float value;            /* velocity 0..1, semitones, pressure 0..1, bend -1..1, a controller 0..1 */
} oro_note_event;

#define ORO_NOTE_ON 1
#define ORO_NOTE_OFF 2
#define ORO_NOTE_TUNING 3
#define ORO_NOTE_PRESSURE 4
#define ORO_NOTE_BEND 5
#define ORO_NOTE_CHANNEL_PRESSURE 6
#define ORO_NOTE_CONTROLLER 7
#define ORO_NOTE_ALL_OFF 8
#define ORO_MAX_NOTE_EVENTS 1024

/* The block's sound in (channel 0 left, 1 right; an effect's only) and out (an effect's
 * replaces it, an instrument's is added to the track's). Each returns the frames copied. */
ORO_IMPORT(audio_in) int oro_audio_in(int channel, float *out, int frames);
ORO_IMPORT(audio_out) int oro_audio_out(int channel, const float *in, int frames);
/* The block's notes (up to cap); returns how many there are. */
ORO_IMPORT(events_in) int oro_events_in(oro_note_event *out, int cap);
/* A note effect's note out, at its frame: 0 sent, -1 not (no room, or not a note effect). */
ORO_IMPORT(event_out) int oro_event_out(int frame, int kind, int channel, int key, float value);
/* A parameter's value now; the song's tempo, its beat at the block's first frame, playing. */
ORO_IMPORT(param) double oro_param(int id);
ORO_IMPORT(tempo) double oro_tempo(void);
ORO_IMPORT(beat) double oro_beat(void);
ORO_IMPORT(playing) int oro_playing(void);
/* What the device keeps besides its parameters (its card sets it: "device.state"). */
ORO_IMPORT(device_state) int oro_device_state(void *out, int cap);

#endif
