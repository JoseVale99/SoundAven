#include <pthread.h>
#include <pipewire/pipewire.h>
#include <spa/param/audio/format-utils.h>

// Both streams dispatch on the same control loop, never a separate RT thread.
#define CAP 8192
struct bridge {
    struct pw_stream *in, *out;
    float fifo[CAP][2];
    unsigned head, count;
    int error;
    bool changed, failed, initial;
    int sync_seq;
    void (*device)(void *,uint32_t,const char *,const char *,const char *,int);
    void *user;
    void (*process)(void *,float *,unsigned);
};
static void state(void *p, enum pw_stream_state old, enum pw_stream_state now, const char *error) {
    (void)old; (void)error;
    if (now == PW_STREAM_STATE_ERROR || now == PW_STREAM_STATE_UNCONNECTED)
        ((struct bridge*)p)->error = -EPIPE;
}
static void out_state(void *p, enum pw_stream_state old, enum pw_stream_state now, const char *error) {
    (void)old; (void)error;
    if (now == PW_STREAM_STATE_ERROR || now == PW_STREAM_STATE_UNCONNECTED)
        ((struct bridge*)p)->failed=true;
}
static void added(void *p,uint32_t id,uint32_t permissions,const char *type,
                  uint32_t version,const struct spa_dict *props) {
    (void)permissions; (void)version;
    struct bridge *b=p;
    if (!props || strcmp(type,PW_TYPE_INTERFACE_Node)) return;
    const char *cls=spa_dict_lookup(props,PW_KEY_MEDIA_CLASS);
    const char *name=spa_dict_lookup(props,PW_KEY_NODE_NAME);
    if (!cls || strcmp(cls,"Audio/Sink") || !name || !strcmp(name,"timbryx")) return;
    b->device(b->user,id,name,spa_dict_lookup(props,PW_KEY_NODE_DESCRIPTION),
              spa_dict_lookup(props,"device.form-factor"),b->initial);
    b->changed=true;
}
static void removed(void *p,uint32_t id) {
    struct bridge *b=p;
    b->device(b->user,id,NULL,NULL,NULL,0);
    b->changed=true;
}
static const struct pw_registry_events registry_events={
    PW_VERSION_REGISTRY_EVENTS,.global=added,.global_remove=removed
};
static void done(void *p,uint32_t id,int seq) {
    struct bridge *b=p;
    if (id==PW_ID_CORE && seq==b->sync_seq) b->initial=false;
}
static const struct pw_core_events core_events={PW_VERSION_CORE_EVENTS,.done=done};
static void capture(void *p) {
    struct bridge *b=p;
    struct pw_buffer *buf;
    while ((buf=pw_stream_dequeue_buffer(b->in))) {
        struct spa_data *d=buf->buffer->datas;
        if (b->out && d->data && d->chunk->offset <= d->maxsize) {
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
static const struct pw_stream_events output={PW_VERSION_STREAM_EVENTS,.state_changed=out_state,.process=playback};
static void init_pw(void) { pw_init(NULL,NULL); }
int timbryx_run(void *user,void (*process)(void*,float*,unsigned),int (*poll_user)(void*),
                void (*device)(void*,uint32_t,const char*,const char*,const char*,int),
                const char *(*target)(void*)) {
    static pthread_once_t init=PTHREAD_ONCE_INIT;
    pthread_once(&init,init_pw);
    struct pw_loop *loop=pw_loop_new(NULL);
    if (!loop) return -ENOMEM;
    struct bridge b={.user=user,.process=process,.device=device,.initial=true};
    pw_loop_enter(loop);
    b.in=pw_stream_new_simple(loop,"Timbryx",pw_properties_new(
        PW_KEY_NODE_NAME,"timbryx",PW_KEY_NODE_DESCRIPTION,"Timbryx",
        PW_KEY_MEDIA_CLASS,"Audio/Sink",PW_KEY_NODE_VIRTUAL,"true",
        PW_KEY_NODE_RATE,"1/48000",SPA_KEY_AUDIO_POSITION,"[ FL FR ]",NULL),&input,&b);
    uint8_t mem[1024];
    struct spa_pod_builder builder=SPA_POD_BUILDER_INIT(mem,sizeof mem);
    const struct spa_pod *fmt=spa_format_audio_raw_build(&builder,SPA_PARAM_EnumFormat,
        &SPA_AUDIO_INFO_RAW_INIT(.format=SPA_AUDIO_FORMAT_F32,.rate=48000,.channels=2,
        .position={SPA_AUDIO_CHANNEL_FL,SPA_AUDIO_CHANNEL_FR}));
    struct pw_registry *registry=NULL;
    struct spa_hook reg_hook={0},core_hook={0};
    if (!b.in) b.error=-ENOMEM;
    if (!b.error) b.error=pw_stream_connect(b.in,PW_DIRECTION_INPUT,PW_ID_ANY,PW_STREAM_FLAG_MAP_BUFFERS,&fmt,1);
    if (!b.error) {
        struct pw_core *core=pw_stream_get_core(b.in);
        registry=pw_core_get_registry(core,PW_VERSION_REGISTRY,0);
        if (!registry) b.error=-EPIPE;
        else {
            pw_core_add_listener(core,&core_hook,&core_events,&b);
            pw_registry_add_listener(registry,&reg_hook,&registry_events,&b);
            b.sync_seq=pw_core_sync(core,PW_ID_CORE,0);
            if (b.sync_seq<0) b.error=b.sync_seq;
        }
    }
    char *current=NULL;
    int retry=0;
    while (!b.error && poll_user(user)) {
        int r=pw_loop_iterate(loop,10);
        if (r<0 && r!=-EINTR) b.error=r;
        if (b.error || b.initial) continue;
        if (b.failed) {
            if (b.out) pw_stream_destroy(b.out);
            b.out=NULL; b.count=b.head=0;
            b.failed=false; retry=50;
        }
        if (!b.changed && !(retry && --retry==0)) continue;
        b.changed=false;
        const char *next=target(user);
        if (b.out && current && next && !strcmp(current,next)) continue;
        // Keep the virtual sink and its incoming links alive across output changes.
        if (b.out) pw_stream_destroy(b.out);
        b.out=NULL; b.failed=false; b.count=b.head=0;
        free(current); current=NULL;
        if (!next) continue;
        current=strdup(next);
        if (!current) {b.error=-ENOMEM;break;}
        b.out=pw_stream_new_simple(loop,"Timbryx Output",pw_properties_new(
            PW_KEY_NODE_NAME,"timbryx.output",PW_KEY_TARGET_OBJECT,next,
            PW_KEY_NODE_DONT_RECONNECT,"true","node.dont-fallback","true",
            PW_KEY_NODE_LATENCY,"256/48000",NULL),&output,&b);
        if (!b.out) {b.error=-ENOMEM;break;}
        if (pw_stream_connect(b.out,PW_DIRECTION_OUTPUT,PW_ID_ANY,
              PW_STREAM_FLAG_MAP_BUFFERS|PW_STREAM_FLAG_AUTOCONNECT|PW_STREAM_FLAG_DONT_RECONNECT,&fmt,1)<0)
            b.failed=true;
    }
    int result=b.error;
    free(current);
    if (registry) {
        spa_hook_remove(&reg_hook);
        spa_hook_remove(&core_hook);
        pw_proxy_destroy((struct pw_proxy*)registry);
    }
    if (b.out) pw_stream_destroy(b.out);
    if (b.in) pw_stream_destroy(b.in);
    pw_loop_leave(loop);
    pw_loop_destroy(loop);
    // Linux EHOSTDOWN is not mapped to Rust ErrorKind::HostUnreachable.
    return result == -EHOSTDOWN ? -EPIPE : result;
}
