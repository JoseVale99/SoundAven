#include <pthread.h>
#include <stdio.h>
#include <stdatomic.h>
#include <spa/node/io.h>
#include <pipewire/pipewire.h>
#include <spa/param/audio/format-utils.h>

// One producer (capture) and one consumer (control loop). On all versions
// capture runs on the data thread; modern PipeWire also runs playback there.
// Publish complete frames before advancing
// write_pos and release slots only after playback has copied their contents.
_Static_assert(ATOMIC_INT_LOCK_FREE == 2, "Audio indices must be lock-free");
#define CAP 8192
struct bridge {
    struct pw_stream *in, *out;
    float fifo[CAP][2];
    atomic_uint read_pos, write_pos;
    int error;
    bool changed, failed, initial, has_requested;
    _Atomic(const struct spa_io_position *) position;
    int sync_seq;
    void (*player)(void *);
    void (*device)(void *,uint32_t,const char *,const char *,const char *,int);
    void *user, *audio_user;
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
    if (!b->initial && cls && !strcmp(cls,"Stream/Output/Audio")
        && name && strcmp(name,"timbryx.output")) b->player(b->user);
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
        if (d->data && d->chunk->offset <= d->maxsize) {
            unsigned n=SPA_MIN(d->chunk->size,d->maxsize-d->chunk->offset)/8;
            const char *src=(char*)d->data+d->chunk->offset;
            unsigned w=atomic_load_explicit(&b->write_pos,memory_order_relaxed);
            unsigned r=atomic_load_explicit(&b->read_pos,memory_order_acquire);
            // Never overwrite a slot the consumer might still be reading.
            n=SPA_MIN(n,CAP-(w-r));
            for (unsigned i=0;i<n;i++)
                memcpy(b->fifo[(w+i)%CAP],src+i*8,8);
            atomic_store_explicit(&b->write_pos,w+n,memory_order_release);
        }
        pw_stream_queue_buffer(b->in,buf);
    }
}
static void discard_fifo(struct bridge *b) {
    unsigned w=atomic_load_explicit(&b->write_pos,memory_order_acquire);
    atomic_store_explicit(&b->read_pos,w,memory_order_release);
}
// Ubuntu 22.04 ships 0.3.48. Its pw_buffer ends before requested.
static bool supports_requested(void) {
    unsigned major, minor, patch;
    return sscanf(pw_get_library_version(),"%u.%u.%u",&major,&minor,&patch)==3 &&
        (major>0 || minor>3 || (minor==3 && patch>=50));
}
static void output_io(void *p,uint32_t id,void *area,uint32_t size) {
    struct bridge *b=p;
    if (id==SPA_IO_Position)
        atomic_store_explicit(&b->position,size>=sizeof(struct spa_io_clock) ? area : NULL,memory_order_release);
}
static void playback(void *p) {
    struct bridge *b=p;
    struct pw_buffer *buf=pw_stream_dequeue_buffer(b->out);
    if (!buf) return;
    struct spa_data *d=buf->buffer->datas;
    uint64_t frames=0;
#if PW_CHECK_VERSION(0,3,50)
    if (b->has_requested) frames=buf->requested;
#endif
    const struct spa_io_position *position=atomic_load_explicit(&b->position,memory_order_acquire);
    if (!frames && position) frames=position->clock.duration;
    unsigned n=SPA_MIN(d->maxsize/8,frames ? frames : 256);
    if (!d->data) n=0;
    unsigned r=atomic_load_explicit(&b->read_pos,memory_order_relaxed);
    unsigned w=atomic_load_explicit(&b->write_pos,memory_order_acquire);
    unsigned take=SPA_MIN(n,w-r);
    for (unsigned i=0;i<take;i++)
        memcpy((char*)d->data+i*8,b->fifo[(r+i)%CAP],8);
    atomic_store_explicit(&b->read_pos,r+take,memory_order_release);
    if (n>take) memset((char*)d->data+take*8,0,(n-take)*8);
    if (n) b->process(b->audio_user,d->data,n);
    d->chunk->offset=0; d->chunk->stride=8; d->chunk->size=n*8;
    buf->size=n;
    pw_stream_queue_buffer(b->out,buf);
}
static const struct pw_stream_events input={PW_VERSION_STREAM_EVENTS,.state_changed=state,.process=capture};
static const struct pw_stream_events output={PW_VERSION_STREAM_EVENTS,.state_changed=out_state,.io_changed=output_io,.process=playback};
static void init_pw(void) { pw_init(NULL,NULL); }
int timbryx_run(void *user,void *audio_user,void (*process)(void*,float*,unsigned),int (*poll_user)(void*),
                void (*device)(void*,uint32_t,const char*,const char*,const char*,int),
                const char *(*target)(void*),void (*player)(void*)) {
    static pthread_once_t init=PTHREAD_ONCE_INIT;
    pthread_once(&init,init_pw);
    struct pw_loop *loop=pw_loop_new(NULL);
    if (!loop) return -ENOMEM;
    struct bridge b={.has_requested=supports_requested(),.user=user,.audio_user=audio_user,.process=process,.device=device,.player=player,.initial=true};
    pw_loop_enter(loop);
    b.in=pw_stream_new_simple(loop,"SoundAven",pw_properties_new(
        PW_KEY_NODE_NAME,"timbryx",PW_KEY_NODE_DESCRIPTION,"SoundAven",
        PW_KEY_MEDIA_CLASS,"Audio/Sink",PW_KEY_NODE_VIRTUAL,"true",
        "node.group","timbryx.bridge","node.want-driver","true",
        PW_KEY_NODE_RATE,"1/48000",SPA_KEY_AUDIO_POSITION,"[ FL FR ]",NULL),&input,&b);
    uint8_t mem[1024];
    struct spa_pod_builder builder=SPA_POD_BUILDER_INIT(mem,sizeof mem);
    const struct spa_pod *fmt=spa_format_audio_raw_build(&builder,SPA_PARAM_EnumFormat,
        &SPA_AUDIO_INFO_RAW_INIT(.format=SPA_AUDIO_FORMAT_F32,.rate=48000,.channels=2,
        .position={SPA_AUDIO_CHANNEL_FL,SPA_AUDIO_CHANNEL_FR}));
    struct pw_registry *registry=NULL;
    struct spa_hook reg_hook={0},core_hook={0};
    if (!b.in) b.error=-ENOMEM;
    // Deferred capture can stop after idle on 0.3.48 and 0.3.65. Only copy
    // the input frames on the data thread. Modern playback runs there too.
    enum pw_stream_flags flags=PW_STREAM_FLAG_MAP_BUFFERS|PW_STREAM_FLAG_RT_PROCESS;
    if (!b.error) b.error=pw_stream_connect(b.in,PW_DIRECTION_INPUT,PW_ID_ANY,flags,&fmt,1);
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
    while (!b.error) {
        int control=poll_user(user);
        if (!(control&1)) break;
        if (control&2) b.changed=true;
        int r=pw_loop_iterate(loop,10);
        if (r<0 && r!=-EINTR) b.error=r;
        if (b.error || b.initial) continue;
        if (b.failed) {
            if (b.out) pw_stream_destroy(b.out);
            b.out=NULL; b.position=NULL; discard_fifo(&b);
            b.failed=false; retry=50;
        }
        if (!b.changed && !(retry && --retry==0)) continue;
        b.changed=false;
        const char *next=target(user);
        if (b.out && current && next && !strcmp(current,next)) continue;
        // Keep the virtual sink and its incoming links alive across output changes.
        if (b.out) pw_stream_destroy(b.out);
        b.out=NULL; b.position=NULL; b.failed=false; discard_fifo(&b);
        free(current); current=NULL;
        if (!next) continue;
        current=strdup(next);
        if (!current) {b.error=-ENOMEM;break;}
        b.out=pw_stream_new_simple(loop,"SoundAven Output",pw_properties_new(
            PW_KEY_NODE_NAME,"timbryx.output","target.object",next,
            // WirePlumber 0.4.8 only reads the legacy property.
            "node.target",next,
            PW_KEY_NODE_DONT_RECONNECT,"true","node.dont-fallback","true",
            "node.group","timbryx.bridge",
            PW_KEY_NODE_LATENCY,"256/48000",NULL),&output,&b);
        if (!b.out) {b.error=-ENOMEM;break;}
        if (pw_stream_connect(b.out,PW_DIRECTION_OUTPUT,PW_ID_ANY,
              PW_STREAM_FLAG_MAP_BUFFERS|PW_STREAM_FLAG_AUTOCONNECT|PW_STREAM_FLAG_DONT_RECONNECT|
              (b.has_requested ? PW_STREAM_FLAG_RT_PROCESS : 0),&fmt,1)<0)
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
