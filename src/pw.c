#include <pipewire/pipewire.h>
#include <spa/param/audio/format-utils.h>

// Both streams dispatch on the same control loop, never a separate RT thread.
#define CAP 8192
struct bridge {
    struct pw_stream *in, *out;
    float fifo[CAP][2];
    unsigned head, count;
    int error;
    void *user;
    void (*process)(void *,float *,unsigned);
};
static void state(void *p, enum pw_stream_state old, enum pw_stream_state now, const char *error) {
    (void)old; (void)error;
    if (now == PW_STREAM_STATE_ERROR || now == PW_STREAM_STATE_UNCONNECTED)
        ((struct bridge*)p)->error = -EPIPE;
}
static void capture(void *p) {
    struct bridge *b=p;
    struct pw_buffer *buf;
    while ((buf=pw_stream_dequeue_buffer(b->in))) {
        struct spa_data *d=buf->buffer->datas;
        if (d->data && d->chunk->offset <= d->maxsize) {
            unsigned n=SPA_MIN(d->chunk->size,d->maxsize-d->chunk->offset)/8;
            const char *src=(char*)d->data+d->chunk->offset;
            for (unsigned i=0;i<n;i++) {
                if (b->count==CAP) { b->head=(b->head+1)%CAP; b->count--; }
                memcpy(b->fifo[(b->head+b->count++)%CAP],src+i*8,8);
            }
        }
        pw_stream_queue_buffer(b->in,buf);
    }
}
static void playback(void *p) {
    struct bridge *b=p;
    struct pw_buffer *buf=pw_stream_dequeue_buffer(b->out);
    if (!buf) return;
    struct spa_data *d=buf->buffer->datas;
    unsigned n=SPA_MIN(d->maxsize/8,buf->requested ? buf->requested : 1024);
    if (!d->data) n=0;
    unsigned take=SPA_MIN(n,b->count);
    for (unsigned i=0;i<take;i++) {
        memcpy((char*)d->data+i*8,b->fifo[b->head],8);
        b->head=(b->head+1)%CAP;
    }
    b->count-=take;
    if (n>take) memset((char*)d->data+take*8,0,(n-take)*8);
    if (n) b->process(b->user,d->data,n);
    d->chunk->offset=0; d->chunk->stride=8; d->chunk->size=n*8;
    buf->size=n;
    pw_stream_queue_buffer(b->out,buf);
}
static const struct pw_stream_events input={PW_VERSION_STREAM_EVENTS,.state_changed=state,.process=capture};
static const struct pw_stream_events output={PW_VERSION_STREAM_EVENTS,.state_changed=state,.process=playback};
int timbryx_run(const char *target,void *user,void (*process)(void*,float*,unsigned),int (*poll_user)(void*)) {
    pw_init(NULL,NULL);
    struct pw_loop *loop=pw_loop_new(NULL);
    if (!loop) return -ENOMEM;
    struct bridge b={.user=user,.process=process};
    pw_loop_enter(loop);
    b.in=pw_stream_new_simple(loop,"Timbryx",pw_properties_new(
        PW_KEY_NODE_NAME,"timbryx",PW_KEY_NODE_DESCRIPTION,"Timbryx",
        PW_KEY_MEDIA_CLASS,"Audio/Sink",PW_KEY_NODE_VIRTUAL,"true",
        PW_KEY_NODE_RATE,"1/48000",SPA_KEY_AUDIO_POSITION,"[ FL FR ]",NULL),&input,&b);
    b.out=pw_stream_new_simple(loop,"Timbryx Output",pw_properties_new(
        PW_KEY_NODE_NAME,"timbryx.output",PW_KEY_TARGET_OBJECT,target,
        PW_KEY_NODE_DONT_RECONNECT,"true","node.dont-fallback","true",
        PW_KEY_NODE_LATENCY,"256/48000",NULL),&output,&b);
    uint8_t mem[1024];
    struct spa_pod_builder builder=SPA_POD_BUILDER_INIT(mem,sizeof mem);
    const struct spa_pod *fmt=spa_format_audio_raw_build(&builder,SPA_PARAM_EnumFormat,
        &SPA_AUDIO_INFO_RAW_INIT(.format=SPA_AUDIO_FORMAT_F32,.rate=48000,.channels=2,
        .position={SPA_AUDIO_CHANNEL_FL,SPA_AUDIO_CHANNEL_FR}));
    if (!b.in || !b.out) b.error=-ENOMEM;
    if (!b.error) b.error=pw_stream_connect(b.in,PW_DIRECTION_INPUT,PW_ID_ANY,PW_STREAM_FLAG_MAP_BUFFERS,&fmt,1);
    if (!b.error) b.error=pw_stream_connect(b.out,PW_DIRECTION_OUTPUT,PW_ID_ANY,PW_STREAM_FLAG_MAP_BUFFERS|PW_STREAM_FLAG_AUTOCONNECT,&fmt,1);
    while (!b.error && poll_user(user)) {
        int r=pw_loop_iterate(loop,10);
        if (r<0 && r!=-EINTR) b.error=r;
    }
    int result=b.error;
    if (b.out) pw_stream_destroy(b.out);
    if (b.in) pw_stream_destroy(b.in);
    pw_loop_leave(loop);
    pw_loop_destroy(loop);
    return result;
}
