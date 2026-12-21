// Two synchronous, receive-only PipeWire monitor ports. Output interleaved floats.
#include <pipewire/pipewire.h>
#include <pipewire/filter.h>
#include <stdio.h>
#include <stdlib.h>
static struct pw_main_loop *loop;
static void *ports[2];
static float audio[48000*30][2];
static unsigned pos,limit;
static void process(void *unused, struct spa_io_position *position) {
    unsigned n=position->clock.duration;
    for(int c=0;c<2;c++){
        const float *p=pw_filter_get_dsp_buffer(ports[c],n);
        if(p) for(unsigned i=0;i<n && pos+i<limit;i++) audio[pos+i][c]=p[i];
    }
    pos+=n;
    if(pos>=limit) pw_main_loop_quit(loop);
}
static const struct pw_filter_events events={PW_VERSION_FILTER_EVENTS,.process=process};
int main(int argc,char **argv) {
    if(argc!=2||atoi(argv[1])<1||atoi(argv[1])>30)return 2;
    limit=atoi(argv[1])*48000;
    pw_init(NULL,NULL);
    loop=pw_main_loop_new(NULL);
    struct pw_filter *f=pw_filter_new_simple(pw_main_loop_get_loop(loop),"Timbryx probe",
        pw_properties_new(PW_KEY_NODE_NAME,"tim_probe",PW_KEY_MEDIA_CLASS,"Stream/Input/Audio",
        PW_KEY_NODE_AUTOCONNECT,"false",PW_KEY_NODE_RATE,"1/48000",NULL),&events,NULL);
    if(!f)return 1;
    for(int i=0;i<2;i++){
        ports[i]=pw_filter_add_port(f,PW_DIRECTION_INPUT,PW_FILTER_PORT_FLAG_MAP_BUFFERS,1,
            pw_properties_new(PW_KEY_FORMAT_DSP,"32 bit float mono audio",PW_KEY_PORT_NAME,i?"out":"in",NULL),NULL,0);
        if(!ports[i])return 1;
    }
    if(pw_filter_connect(f,PW_FILTER_FLAG_NONE,NULL,0)<0)return 1;
    pw_main_loop_run(loop);
    pw_filter_destroy(f);
    pw_main_loop_destroy(loop);
    return fwrite(audio,sizeof(audio[0]),limit,stdout)!=limit;
}
