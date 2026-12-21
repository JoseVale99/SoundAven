#include <math.h>
// Normalized correlation across all possible lags up to 171 ms at 48 kHz.
void corr(const float *x,int i,double *out) {
    for(int lag=0;lag<=8200;lag++){
        double a=0,b=0,c=0;
        for(int k=i;k<i+3550;k++){
            double u=x[k*2],v=x[(k+lag)*2+1];
            a+=u*u; b+=v*v; c+=u*v;
        }
        out[lag]=c/sqrt(1e-40+a*b);
    }
}
