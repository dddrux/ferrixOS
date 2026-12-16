// img.h - decodificadores de imagem sem libc: PNG, JPEG (baseline + progressivo), GIF, BMP, TGA, PNM (P1-P6), QOI.
// Quem inclui precisa ter: typedef u8/u32, memcpy/memset, im_alloc(n) (memoria ZERADA, NULL se falhar) e im_free(p,n).
// Saida: u32 por pixel = 0xAARRGGBB (nao pre-multiplicado). Inteiros apenas (rx e compilado com -mgeneral-regs-only).
typedef unsigned short im_u16; typedef short im_s16;
typedef struct{int w,h;u32*px;}im_t;
static const char*im_er;
#define IM_ERR(m) (im_er=(m),-1)
static u32 im_be32(const u8*p){return (u32)p[0]<<24|(u32)p[1]<<16|(u32)p[2]<<8|p[3];}
static u32 im_le32(const u8*p){return (u32)p[3]<<24|(u32)p[2]<<16|(u32)p[1]<<8|p[0];}
static int im_le16(const u8*p){return p[0]|p[1]<<8;}
static int im_be16(const u8*p){return p[0]<<8|p[1];}
static int im_new(im_t*o,int w,int h){
  if(w<=0||h<=0||w>16384||h>16384||(u32)w*(u32)h>(16u<<20))return IM_ERR("imagem grande demais");
  o->w=w;o->h=h;o->px=(u32*)im_alloc((u32)w*h*4); if(!o->px)return IM_ERR("sem memoria"); return 0; }
static int im_clamp(int v){return v<0?0:v>255?255:v;}
#define IM_RGB(r,g,b) (0xFF000000u|(u32)(r)<<16|(u32)(g)<<8|(u32)(b))

// ===================== inflate (zlib) =====================
typedef struct{const u8*s;u32 n,p,bb;int bc;u8*o;u32 on,op;int er;}im_inf;
static u32 im_bits(im_inf*z,int k){ while(z->bc<k){ if(z->p>=z->n){z->er=1;return 0;} z->bb|=(u32)z->s[z->p++]<<z->bc; z->bc+=8; }
  u32 v=z->bb&((1u<<k)-1); z->bb>>=k; z->bc-=k; return v; }
typedef struct{im_u16 cnt[16],sym[288];}im_huf;
static void im_hb(im_huf*h,const u8*len,int n){ im_u16 off[16]; int i; for(i=0;i<16;i++)h->cnt[i]=0; for(i=0;i<n;i++)h->cnt[len[i]]++; h->cnt[0]=0;
  off[0]=off[1]=0; for(i=1;i<15;i++)off[i+1]=off[i]+h->cnt[i]; for(i=0;i<n;i++)if(len[i])h->sym[off[len[i]]++]=i; }
static int im_hd(im_inf*z,const im_huf*h){ int code=0,first=0,idx=0;
  for(int l=1;l<16;l++){ code|=(int)im_bits(z,1); int c=h->cnt[l]; if(code-c<first){ int k=idx+code-first; return (k<0||k>=288)?-1:h->sym[k]; }
    idx+=c; first+=c; first<<=1; code<<=1; if(z->er)return -1; } return -1; }
static int im_infl(im_inf*z){
  static const im_u16 lb[29]={3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258},
    db[30]={1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577};
  static const u8 le[29]={0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0},de[30]={0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13},
    ord[19]={16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15};
  if(z->n<2||(z->s[0]&15)!=8)return -1; z->p=2; int last;
  do{ last=(int)im_bits(z,1); int t=(int)im_bits(z,2); if(z->er)return -1;
    if(t==0){ z->bb=0;z->bc=0; if(z->p+4>z->n)return -1; u32 l=z->s[z->p]|(u32)z->s[z->p+1]<<8; z->p+=4;
      if(z->p+l>z->n||z->op+l>z->on)return -1; memcpy(z->o+z->op,z->s+z->p,l); z->op+=l; z->p+=l; }
    else if(t==3)return -1;
    else{ im_huf lh,dh; u8 ln[320]; int i;
      if(t==1){ for(i=0;i<144;i++)ln[i]=8; for(;i<256;i++)ln[i]=9; for(;i<280;i++)ln[i]=7; for(;i<288;i++)ln[i]=8; im_hb(&lh,ln,288); for(i=0;i<30;i++)ln[i]=5; im_hb(&dh,ln,30); }
      else{ int nl=(int)im_bits(z,5)+257,nd=(int)im_bits(z,5)+1,nc=(int)im_bits(z,4)+4; if(nl>286||nd>30)return -1; u8 cl[19]; for(i=0;i<19;i++)cl[i]=0;
        for(i=0;i<nc;i++)cl[ord[i]]=(u8)im_bits(z,3); im_huf ch; im_hb(&ch,cl,19); int k=0;
        while(k<nl+nd){ int s=im_hd(z,&ch); if(s<0)return -1; if(s<16)ln[k++]=(u8)s; else{ int rep,v=0;
            if(s==16){ if(!k)return -1; v=ln[k-1]; rep=3+(int)im_bits(z,2);} else if(s==17)rep=3+(int)im_bits(z,3); else rep=11+(int)im_bits(z,7);
            if(k+rep>nl+nd)return -1; while(rep--)ln[k++]=(u8)v; } }
        im_hb(&lh,ln,nl); im_hb(&dh,ln+nl,nd); }
      for(;;){ int s=im_hd(z,&lh); if(s<0||z->er)return -1;
        if(s<256){ if(z->op>=z->on)return -1; z->o[z->op++]=(u8)s; }
        else if(s==256)break;
        else{ s-=257; if(s>=29)return -1; u32 l=lb[s]+im_bits(z,le[s]); int ds=im_hd(z,&dh); if(ds<0||ds>=30)return -1; u32 d=db[ds]+im_bits(z,de[ds]);
          if(d>z->op||z->op+l>z->on)return -1; for(;l;l--,z->op++)z->o[z->op]=z->o[z->op-d]; } } }
  }while(!last);
  return 0; }

// ===================== PNG =====================
typedef struct{int ct,bd,key,kr,kg,kb;u8 pal[256][3],pa[256];}im_pn;
static u32 im_samp(const u8*r,int i,int bd){ if(bd==8)return r[i]; if(bd==16)return (u32)r[2*i]<<8|r[2*i+1]; int b=i*bd; return (r[b>>3]>>(8-bd-(b&7)))&((1<<bd)-1); }
static u32 im_ppx(const u8*r,int i,const im_pn*q){ int bd=q->bd; u32 v,a=255;
  switch(q->ct){
  case 0: v=im_samp(r,i,bd); if(q->key>=0&&(int)v==q->kr)a=0; if(bd==16)v>>=8; else if(bd<8)v=v*255/((1u<<bd)-1); return a<<24|(IM_RGB(v,v,v)&0xFFFFFF);
  case 2:{ u32 R,G,B; if(bd==8){R=r[3*i];G=r[3*i+1];B=r[3*i+2]; if(q->key>=0&&(int)R==q->kr&&(int)G==q->kg&&(int)B==q->kb)a=0;}
    else{ R=im_samp(r,3*i,16);G=im_samp(r,3*i+1,16);B=im_samp(r,3*i+2,16); if(q->key>=0&&(int)R==q->kr&&(int)G==q->kg&&(int)B==q->kb)a=0; R>>=8;G>>=8;B>>=8; }
    return a<<24|(R<<16|G<<8|B); }
  case 3: v=im_samp(r,i,bd); return (u32)q->pa[v&255]<<24|(u32)q->pal[v&255][0]<<16|(u32)q->pal[v&255][1]<<8|q->pal[v&255][2];
  case 4: v=bd==8?r[2*i]:r[4*i]; a=bd==8?r[2*i+1]:r[4*i+2]; return a<<24|(v<<16|v<<8|v);
  default:{ if(bd==8)return (u32)r[4*i+3]<<24|(u32)r[4*i]<<16|(u32)r[4*i+1]<<8|r[4*i+2]; return (u32)r[8*i+6]<<24|(u32)r[8*i]<<16|(u32)r[8*i+2]<<8|r[8*i+4]; } } }
static void im_unf(u8*row,const u8*pv,int len,int bpp,int f){ int i;
  switch(f){
  case 1: for(i=bpp;i<len;i++)row[i]=(u8)(row[i]+row[i-bpp]); break;
  case 2: for(i=0;i<len;i++)row[i]=(u8)(row[i]+pv[i]); break;
  case 3: for(i=0;i<len;i++)row[i]=(u8)(row[i]+(((i>=bpp?row[i-bpp]:0)+pv[i])>>1)); break;
  case 4: for(i=0;i<len;i++){ int a=i>=bpp?row[i-bpp]:0,b=pv[i],c=i>=bpp?pv[i-bpp]:0,p=a+b-c,pa=p>a?p-a:a-p,pb=p>b?p-b:b-p,pc=p>c?p-c:c-p;
      row[i]=(u8)(row[i]+((pa<=pb&&pa<=pc)?a:(pb<=pc)?b:c)); } break; } }
static int im_png(const u8*d,u32 n,im_t*o){
  static const int XS[7]={0,4,0,2,0,1,0},YS[7]={0,0,4,0,2,0,1},DX[7]={8,8,4,4,2,2,1},DY[7]={8,8,8,4,4,2,2};
  im_pn q; memset(&q,0,sizeof q); memset(q.pa,255,256); q.key=-1; int w=0,h=0,il=0,np=0,seen=0; u32 p=8,tot=0,nidat=0; const u8*first=0;
  for(int pass=0;pass<2;pass++){ p=8; u32 cp=0; u8*cat=pass?(u8*)first:0; (void)cat;
    while(p+12<=n){ u32 L=im_be32(d+p); const u8*c=d+p+8; if(L>n||p+12+L>n)break; u32 ty=im_be32(d+p+4);
      if(pass==0){
        if(ty==0x49484452&&L>=13){ w=(int)im_be32(c);h=(int)im_be32(c+4);q.bd=c[8];q.ct=c[9];il=c[12];seen=1; }
        else if(ty==0x504C5445){ np=L/3; if(np>256)np=256; for(int i=0;i<np;i++){q.pal[i][0]=c[3*i];q.pal[i][1]=c[3*i+1];q.pal[i][2]=c[3*i+2];} }
        else if(ty==0x74524E53){ if(q.ct==3){ for(u32 i=0;i<L&&i<256;i++)q.pa[i]=c[i]; } else if(q.ct==0&&L>=2){q.key=1;q.kr=im_be16(c);} else if(q.ct==2&&L>=6){q.key=1;q.kr=im_be16(c);q.kg=im_be16(c+2);q.kb=im_be16(c+4);} }
        else if(ty==0x49444154){ if(!first)first=c; tot+=L; nidat++; }
        else if(ty==0x49454E44)break;
      } else { (void)cp; }
      p+=12+L; if(pass==0&&ty==0x49454E44)break; }
    if(pass==0)break; }
  if(!seen||!tot)return IM_ERR("PNG invalido"); if(q.bd!=1&&q.bd!=2&&q.bd!=4&&q.bd!=8&&q.bd!=16)return IM_ERR("PNG: profundidade invalida");
  int ch=q.ct==0?1:q.ct==2?3:q.ct==3?1:q.ct==4?2:q.ct==6?4:0; if(!ch)return IM_ERR("PNG: tipo de cor invalido");
  if(q.ct==3&&q.bd==16)return IM_ERR("PNG invalido"); if((q.ct==2||q.ct==4||q.ct==6)&&q.bd<8)return IM_ERR("PNG invalido");
  if(im_new(o,w,h))return -1;
  int bits=ch*q.bd,bpp=bits>=8?bits/8:1; u32 raw=0; int ps[7][2];
  if(!il){ raw=(u32)h*(1+((u32)w*bits+7)/8); }
  else for(int s=0;s<7;s++){ int pw=(w-XS[s]+DX[s]-1)/DX[s],ph=(h-YS[s]+DY[s]-1)/DY[s]; ps[s][0]=pw;ps[s][1]=ph; if(pw>0&&ph>0)raw+=(u32)ph*(1+((u32)pw*bits+7)/8); }
  // junta os IDAT
  u8*cz=0; const u8*src=first; if(nidat>1){ cz=(u8*)im_alloc(tot); if(!cz){im_free(o->px,(u32)w*h*4);o->px=0;return IM_ERR("sem memoria");} u32 cp=0; p=8;
    while(p+12<=n){ u32 L=im_be32(d+p); if(L>n||p+12+L>n)break; if(im_be32(d+p+4)==0x49444154){memcpy(cz+cp,d+p+8,L);cp+=L;} p+=12+L; } src=cz; }
  u8*rb=(u8*)im_alloc(raw+1); u32 mw=((u32)w*bits+7)/8+1; u8*zr=(u8*)im_alloc(mw+8);
  if(!rb||!zr){ if(rb)im_free(rb,raw+1); if(zr)im_free(zr,mw+8); if(cz)im_free(cz,tot); im_free(o->px,(u32)w*h*4);o->px=0; return IM_ERR("sem memoria"); }
  im_inf z; memset(&z,0,sizeof z); z.s=src;z.n=tot;z.o=rb;z.on=raw; int r=im_infl(&z); int bad=(r<0&&z.op==0);
  if(!bad){ u32 pos=0; for(int s=0;s<(il?7:1);s++){ int pw=il?ps[s][0]:w,ph=il?ps[s][1]:h; if(pw<=0||ph<=0)continue; u32 rl=((u32)pw*bits+7)/8; const u8*pv=zr;
      for(int y=0;y<ph;y++){ if(pos+1+rl>raw)break; u8*row=rb+pos+1; im_unf(row,pv,(int)rl,bpp,rb[pos]&7);
        int yy=il?YS[s]+y*DY[s]:y; u32*dst=o->px+(u32)yy*w; for(int x=0;x<pw;x++)dst[il?XS[s]+x*DX[s]:x]=im_ppx(row,x,&q); pv=row; pos+=1+rl; } } }
  im_free(rb,raw+1); im_free(zr,mw+8); if(cz)im_free(cz,tot);
  if(bad){ im_free(o->px,(u32)w*h*4);o->px=0; return IM_ERR("PNG: dados corrompidos"); }
  return 0; }

// ===================== JPEG =====================
static const u8 im_zz[64]={0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63};
typedef struct{u8 bits[17];u8 val[256];int mn[17],mx[17],vp[17];}im_jh;
typedef struct{int id,h,v,tq,bw,bh,pw,ph,dcp,td,ta;im_s16*co;u32 cos;u8*pl;u32 pls;}im_jc;
typedef struct{int w,h,nc,hm,vm,mcx,mcy,prog,ri,adobe,sof;im_jc c[4];im_u16 qt[4][64];im_jh hd[2][4];}im_j;
typedef struct{const u8*p,*e;u32 b;int c,hit;}im_br;
static int im_gb(im_br*r){ if(!r->c){ u32 v=0; if(!r->hit&&r->p<r->e){ v=*r->p++; if(v==0xFF){ if(r->p<r->e&&*r->p==0)r->p++; else{r->hit=1;r->p--;v=0;} } } r->b=v;r->c=8; }
  r->c--; return (int)((r->b>>r->c)&1); }
static int im_gbn(im_br*r,int n){ int v=0; while(n-->0)v=v<<1|im_gb(r); return v; }
static int im_ext(int v,int s){ return v<(1<<(s-1))?v-(1<<s)+1:v; }
static void im_jhb(im_jh*h){ int code=0,k=0; for(int l=1;l<=16;l++){ h->vp[l]=k; h->mn[l]=code; code+=h->bits[l]; k+=h->bits[l]; h->mx[l]=h->bits[l]?code-1:-1; code<<=1; } }
static int im_jd(im_br*r,const im_jh*h){ int code=0; for(int l=1;l<=16;l++){ code=code<<1|im_gb(r); if(h->mx[l]>=0&&code<=h->mx[l]){ int k=h->vp[l]+code-h->mn[l]; return k<256?h->val[k]:0; } } return 0; }
typedef struct{im_br br;int prog,ss,se,ah,al,eob;}im_sc;
static void im_blk(im_sc*s,const im_jh*dc,const im_jh*ac,int*pred,im_s16*b){ im_br*r=&s->br; int k,t,rs,rr,sz;
  if(!s->prog){ t=im_jd(r,dc)&15; *pred+=t?im_ext(im_gbn(r,t),t):0; b[0]=(im_s16)*pred;
    for(k=1;k<64;){ rs=im_jd(r,ac); rr=rs>>4; sz=rs&15; if(!sz){ if(rr!=15)break; k+=16; continue; } k+=rr; if(k>63)break; b[im_zz[k]]=(im_s16)im_ext(im_gbn(r,sz),sz); k++; } return; }
  if(s->ss==0){ if(s->ah==0){ t=im_jd(r,dc)&15; *pred+=t?im_ext(im_gbn(r,t),t):0; b[0]=(im_s16)(*pred*(1<<s->al)); } else if(im_gb(r))b[0]|=(im_s16)(1<<s->al); return; }
  if(s->ah==0){ if(s->eob>0){s->eob--;return;}
    for(k=s->ss;k<=s->se;k++){ rs=im_jd(r,ac); rr=rs>>4; sz=rs&15;
      if(sz){ k+=rr; if(k>63)break; b[im_zz[k]]=(im_s16)(im_ext(im_gbn(r,sz),sz)*(1<<s->al)); }
      else{ if(rr==15){k+=15;continue;} s->eob=1<<rr; if(rr)s->eob+=im_gbn(r,rr); s->eob--; break; } } return; }
  { int p1=1<<s->al,m1=-p1; k=s->ss;
    if(s->eob==0){ for(;k<=s->se;k++){ rs=im_jd(r,ac); rr=rs>>4; sz=rs&15; int nv=0;
        if(sz){ nv=im_gb(r)?p1:m1; } else if(rr!=15){ s->eob=1<<rr; if(rr)s->eob+=im_gbn(r,rr); break; }
        do{ im_s16*q=b+im_zz[k]; if(*q){ if(im_gb(r)&&!(*q&p1))*q=(im_s16)(*q+(*q>=0?p1:m1)); } else{ if(--rr<0)break; } k++; }while(k<=s->se);
        if(nv&&k<64)b[im_zz[k]]=(im_s16)nv; } }
    if(s->eob>0){ for(;k<=s->se;k++){ im_s16*q=b+im_zz[k]; if(*q&&im_gb(r)&&!(*q&p1))*q=(im_s16)(*q+(*q>=0?p1:m1)); } s->eob--; } } }
static int im_jscan(im_j*j,const u8*p,const u8*e,int ns,const int*ci,int ss,int se,int ah,int al,const u8**endp){
  im_sc s; memset(&s,0,sizeof s); s.br.p=p;s.br.e=e;s.prog=j->prog;s.ss=ss;s.se=se;s.ah=ah;s.al=al; int cnt=0,i;
  for(i=0;i<j->nc;i++)j->c[i].dcp=0;
#define RST() if(j->ri&&cnt&&cnt%j->ri==0){ s.br.c=0;s.br.hit=0; const u8*q=s.br.p; while(q+1<e&&!(q[0]==0xFF&&q[1]>=0xD0&&q[1]<=0xD7))q++; s.br.p=q+1<e?q+2:e; s.eob=0; for(int t=0;t<j->nc;t++)j->c[t].dcp=0; }
  if(ns==1){ im_jc*c=&j->c[ci[0]]; for(int by=0;by<c->bh;by++)for(int bx=0;bx<c->bw;bx++){ RST(); im_blk(&s,&j->hd[0][c->td],&j->hd[1][c->ta],&c->dcp,c->co+((u32)by*c->pw+bx)*64); cnt++; } }
  else for(int my=0;my<j->mcy;my++)for(int mx=0;mx<j->mcx;mx++){ RST();
    for(i=0;i<ns;i++){ im_jc*c=&j->c[ci[i]]; for(int v=0;v<c->v;v++)for(int h=0;h<c->h;h++)
        im_blk(&s,&j->hd[0][c->td],&j->hd[1][c->ta],&c->dcp,c->co+((u32)(my*c->v+v)*c->pw+(mx*c->h+h))*64); } cnt++; }
  const u8*q=s.br.p; while(q+1<e&&!(q[0]==0xFF&&q[1]!=0&&!(q[1]>=0xD0&&q[1]<=0xD7)&&q[1]!=0xFF))q++; *endp=q; return 0; }
#define IM_IDCT(s0,s1,s2,s3,s4,s5,s6,s7) int t0,t1,t2,t3,p1,p2,p3,p4,p5,x0,x1,x2,x3; \
  p2=s2;p3=s6;p1=(p2+p3)*2217;t2=p1+p3*-7567;t3=p1+p2*3135;p2=s0;p3=s4;t0=(p2+p3)*4096;t1=(p2-p3)*4096;x0=t0+t3;x3=t0-t3;x1=t1+t2;x2=t1-t2; \
  t0=s7;t1=s5;t2=s3;t3=s1;p3=t0+t2;p4=t1+t3;p1=t0+t3;p2=t1+t2;p5=(p3+p4)*4816;t0=t0*1223;t1=t1*8410;t2=t2*12586;t3=t3*6149; \
  p1=p5+p1*-3686;p2=p5+p2*-10498;p3=p3*-8034;p4=p4*-1598;t3+=p1+p4;t2+=p2+p3;t1+=p2+p4;t0+=p1+p3;
static void im_idct(const im_s16*co,const im_u16*qt,u8*out,int stride){ int v[64],d[64],i; for(i=0;i<64;i++)d[i]=co[i]*qt[i];
  for(i=0;i<8;i++){ if(!d[8+i]&&!d[16+i]&&!d[24+i]&&!d[32+i]&&!d[40+i]&&!d[48+i]&&!d[56+i]){ int dc=d[i]*4; for(int k=0;k<8;k++)v[k*8+i]=dc; }
    else{ IM_IDCT(d[i],d[8+i],d[16+i],d[24+i],d[32+i],d[40+i],d[48+i],d[56+i]) x0+=512;x1+=512;x2+=512;x3+=512;
      v[i]=(x0+t3)>>10;v[56+i]=(x0-t3)>>10;v[8+i]=(x1+t2)>>10;v[48+i]=(x1-t2)>>10;v[16+i]=(x2+t1)>>10;v[40+i]=(x2-t1)>>10;v[24+i]=(x3+t0)>>10;v[32+i]=(x3-t0)>>10; } }
  for(i=0;i<8;i++){ const int*s=v+i*8; u8*o=out+i*stride; IM_IDCT(s[0],s[1],s[2],s[3],s[4],s[5],s[6],s[7]) int bias=65536+(128<<17); x0+=bias;x1+=bias;x2+=bias;x3+=bias;
    o[0]=(u8)im_clamp((x0+t3)>>17);o[7]=(u8)im_clamp((x0-t3)>>17);o[1]=(u8)im_clamp((x1+t2)>>17);o[6]=(u8)im_clamp((x1-t2)>>17);
    o[2]=(u8)im_clamp((x2+t1)>>17);o[5]=(u8)im_clamp((x2-t1)>>17);o[3]=(u8)im_clamp((x3+t0)>>17);o[4]=(u8)im_clamp((x3-t0)>>17); } }
static int im_jpg(const u8*d,u32 n,im_t*o){
  im_j*j=(im_j*)im_alloc(sizeof(im_j)); if(!j)return IM_ERR("sem memoria"); j->adobe=-1; int rc=-1,scans=0,i; u32 p=2; im_er="JPEG invalido"; o->px=0;
  while(p+4<=n){ if(d[p]!=0xFF){p++;continue;} int m=d[p+1]; if(m==0xFF){p++;continue;} p+=2; if(m==0||m==1||(m>=0xD0&&m<=0xD8))continue; if(m==0xD9)break;
    if(p+2>n)break; u32 L=(u32)im_be16(d+p); if(L<2||p+L>n)break; const u8*s=d+p+2; u32 sl=L-2;
    if(m==0xDB){ u32 k=0; while(k<sl){ int pq=s[k]>>4,tq=s[k]&3; k++; for(i=0;i<64;i++){ if(k+(pq?2:1)>sl)goto done; j->qt[tq][im_zz[i]]=pq?(im_u16)im_be16(s+k):s[k]; k+=pq?2:1; } } }
    else if(m==0xC4){ u32 k=0; while(k+17<=sl){ int tc=s[k]>>4,th=s[k]&3; im_jh*h=&j->hd[tc&1][th]; int tot=0; for(i=1;i<=16;i++){h->bits[i]=s[k+i];tot+=s[k+i];} k+=17; if(tot>256||k+tot>sl)goto done; memcpy(h->val,s+k,tot); k+=tot; im_jhb(h); } }
    else if(m==0xDD){ if(sl>=2)j->ri=im_be16(s); }
    else if(m==0xEE){ if(sl>=12&&s[0]=='A'&&s[1]=='d'&&s[2]=='o'&&s[3]=='b'&&s[4]=='e')j->adobe=s[11]; }
    else if(m==0xC0||m==0xC1||m==0xC2){ if(j->sof||sl<6||s[0]!=8){im_er="JPEG: so 8 bits/baseline/progressivo";goto done;} j->sof=1;j->prog=m==0xC2;j->h=im_be16(s+1);j->w=im_be16(s+3);j->nc=s[5];
      if(j->nc!=1&&j->nc!=3&&j->nc!=4)goto done; if(sl<(u32)6+3*j->nc)goto done; if(im_new(o,j->w,j->h))goto done;
      for(i=0;i<j->nc;i++){ im_jc*c=&j->c[i]; c->id=s[6+3*i];c->h=s[7+3*i]>>4;c->v=s[7+3*i]&15;c->tq=s[8+3*i]&3; if(c->h<1||c->h>4||c->v<1||c->v>4)goto done; if(c->h>j->hm)j->hm=c->h; if(c->v>j->vm)j->vm=c->v; }
      j->mcx=(j->w+8*j->hm-1)/(8*j->hm); j->mcy=(j->h+8*j->vm-1)/(8*j->vm);
      for(i=0;i<j->nc;i++){ im_jc*c=&j->c[i]; c->pw=j->mcx*c->h;c->ph=j->mcy*c->v; c->bw=(((j->w*c->h+j->hm-1)/j->hm)+7)/8; c->bh=(((j->h*c->v+j->vm-1)/j->vm)+7)/8;
        c->cos=(u32)c->pw*c->ph*64*2; c->co=(im_s16*)im_alloc(c->cos); if(!c->co){im_er="sem memoria";goto done;} } }
    else if((m>=0xC3&&m<=0xCF&&m!=0xC4&&m!=0xC8&&m!=0xCC)){ im_er="JPEG: codificacao nao suportada (aritmetica/sem perdas)"; goto done; }
    else if(m==0xDA){ if(!j->sof||sl<1)goto done; int ns=s[0]; if(ns<1||ns>4||sl<(u32)4+2*ns)goto done; int ci[4];
      for(i=0;i<ns;i++){ int id=s[1+2*i],k=-1; for(int t=0;t<j->nc;t++)if(j->c[t].id==id)k=t; if(k<0)goto done; ci[i]=k; j->c[k].td=(s[2+2*i]>>4)&3; j->c[k].ta=s[2+2*i]&3; }
      int ss=s[1+2*ns],se=s[2+2*ns],ah=s[3+2*ns]>>4,al=s[3+2*ns]&15; if(!j->prog){ss=0;se=63;ah=al=0;} if(se>63||ss>se)goto done;
      const u8*ep; im_jscan(j,s+sl,d+n,ns,ci,ss,se,ah,al,&ep); scans++; p=(u32)(ep-d); continue; }
    p+=L; }
  if(!scans||!j->sof)goto done;
  { u32 pls=0; for(i=0;i<j->nc;i++){ im_jc*c=&j->c[i]; c->pls=(u32)c->pw*8*c->ph*8; c->pl=(u8*)im_alloc(c->pls); if(!c->pl){im_er="sem memoria";goto done;}
      for(int by=0;by<c->ph;by++)for(int bx=0;bx<c->pw;bx++)im_idct(c->co+((u32)by*c->pw+bx)*64,j->qt[c->tq],c->pl+(u32)by*8*c->pw*8+bx*8,c->pw*8);
      im_free(c->co,c->cos); c->co=0; } (void)pls;
    int rgb=0,ycck=0; if(j->nc==3){ if(j->adobe==0)rgb=1; else if(j->adobe<0&&j->c[0].id=='R'&&j->c[1].id=='G'&&j->c[2].id=='B')rgb=1; } if(j->nc==4)ycck=j->adobe==2;
    for(int y=0;y<j->h;y++){ u32*dst=o->px+(u32)y*j->w; const u8*row[4]; for(i=0;i<j->nc;i++)row[i]=j->c[i].pl+(u32)(y*j->c[i].v/j->vm)*j->c[i].pw*8;
      for(int x=0;x<j->w;x++){ int s[4]; for(i=0;i<j->nc;i++)s[i]=row[i][x*j->c[i].h/j->hm];
        if(j->nc==1){ dst[x]=IM_RGB(s[0],s[0],s[0]); continue; }
        int r,g,b; if(j->nc==3&&rgb){r=s[0];g=s[1];b=s[2];}
        else{ int cb=s[1]-128,cr=s[2]-128; r=im_clamp(s[0]+((91881*cr+32768)>>16)); g=im_clamp(s[0]-((22554*cb+46802*cr+32768)>>16)); b=im_clamp(s[0]+((116130*cb+32768)>>16)); }
        if(j->nc==4){ if(!ycck){r=s[0];g=s[1];b=s[2];} r=r*s[3]/255;g=g*s[3]/255;b=b*s[3]/255; }
        dst[x]=IM_RGB(r,g,b); } }
    rc=0; }
done:
  for(i=0;i<4;i++){ if(j->c[i].co)im_free(j->c[i].co,j->c[i].cos); if(j->c[i].pl)im_free(j->c[i].pl,j->c[i].pls); }
  im_free(j,sizeof(im_j)); if(rc<0&&o->px){ im_free(o->px,(u32)o->w*o->h*4); o->px=0; } return rc; }

// ===================== GIF (primeiro quadro) =====================
static int im_gif(const u8*d,u32 n,im_t*o){
  if(n<14)return IM_ERR("GIF invalido"); int W=im_le16(d+6),H=im_le16(d+8),fl=d[10]; u32 p=13; const u8*gct=0; int gn=0,tr=-1;
  if(fl&0x80){ gn=2<<(fl&7); gct=d+p; p+=3*gn; if(p>n)return IM_ERR("GIF invalido"); }
  while(p<n){ int b=d[p++];
    if(b==0x21){ if(p>=n)break; int lb=d[p++]; if(lb==0xF9&&p+5<=n&&d[p]>=4){ if(d[p+1]&1)tr=d[p+4]; }
      while(p<n&&d[p]){ p+=d[p]+1; } p++; }
    else if(b==0x2C){ if(p+9>n)break; int fx=im_le16(d+p),fy=im_le16(d+p+2),fw=im_le16(d+p+4),fh=im_le16(d+p+6),ff=d[p+8]; p+=9;
      const u8*ct=gct; int cn=gn; if(ff&0x80){ cn=2<<(ff&7); ct=d+p; p+=3*cn; } if(!ct||p+2>n)return IM_ERR("GIF invalido");
      if(W<=0||H<=0)return IM_ERR("GIF invalido"); if(im_new(o,W,H))return -1; int mc=d[p++]; if(mc<2||mc>11){ im_free(o->px,(u32)W*H*4);o->px=0;return IM_ERR("GIF invalido"); }
      u32 q=p,tot=0; while(q<n&&d[q]){ tot+=d[q]; q+=d[q]+1; } u8*dat=(u8*)im_alloc(tot+4); static im_u16 pre[4096]; static u8 suf[4096],stk[4097];
      if(!dat){ im_free(o->px,(u32)W*H*4);o->px=0;return IM_ERR("sem memoria"); }
      u32 c=0; q=p; while(q<n&&d[q]){ u32 L=d[q]; if(q+1+L>n)L=n-q-1; memcpy(dat+c,d+q+1,L); c+=L; q+=d[q]+1; }
      int clr=1<<mc,eoi=clr+1,nx=eoi+1,cs=mc+1,old=-1,fst=0; u32 ip=0,acc=0; int nb=0,x=0,r=0; u32 npix=(u32)fw*fh,op=0;
      while(op<npix){ while(nb<cs){ if(ip>=c)goto gdone; acc|=(u32)dat[ip++]<<nb; nb+=8; } int code=(int)(acc&((1u<<cs)-1)); acc>>=cs; nb-=cs;
        if(code==clr){cs=mc+1;nx=eoi+1;old=-1;continue;} if(code==eoi)break; int in=code,sp=0;
        if(old<0){ if(code>=clr)break; stk[sp++]=(u8)code; fst=code; }
        else{ if(code>nx)break; if(code>=nx){ stk[sp++]=(u8)fst; code=old; } while(code>=clr){ if(sp>=4096)goto gdone; stk[sp++]=suf[code]; code=pre[code]; } fst=code; stk[sp++]=(u8)code;
          if(nx<4096){ pre[nx]=(im_u16)old; suf[nx]=(u8)fst; nx++; if(nx==(1<<cs)&&cs<12)cs++; } }
        old=in;
        while(sp){ int ix=stk[--sp]; int yy=r; if(ff&0x40){ static const int st[4]={0,4,2,1},sp2[4]={8,8,4,2}; int cnt=0; for(int t=0;t<4;t++){ int nr=(fh-st[t]+sp2[t]-1)/sp2[t]; if(r<cnt+nr){yy=st[t]+(r-cnt)*sp2[t];break;} cnt+=nr; } }
          int px=fx+x,py=fy+yy; if(px<W&&py<H&&px>=0&&py>=0){ if(ix==tr||ix>=cn)o->px[(u32)py*W+px]=0; else o->px[(u32)py*W+px]=IM_RGB(ct[3*ix],ct[3*ix+1],ct[3*ix+2]); }
          op++; if(++x>=fw){x=0;r++;} } }
gdone: im_free(dat,tot+4); return 0; }
    else break; }
  return IM_ERR("GIF sem imagem"); }

// ===================== BMP =====================
static int im_bmpch(u32 v,u32 mask,int*sh){ if(!mask){*sh=0;return 0;} int s=0,b=0; while(!(mask&1)){mask>>=1;s++;} while(mask&1){mask>>=1;b++;} int x=(int)((v>>s)&((1u<<b)-1)); *sh=b; return b>=8?x>>(b-8):b==0?0:(x*255)/((1<<b)-1); }
static int im_bmp(const u8*d,u32 n,im_t*o){
  if(n<26)return IM_ERR("BMP invalido"); u32 off=im_le32(d+10),dib=im_le32(d+14); int w,h,bpp,comp=0,top=0; u32 nc=0,pe=4;
  if(dib==12){ w=im_le16(d+18);h=im_le16(d+20);bpp=im_le16(d+24);pe=3; } else{ if(dib<40||n<54)return IM_ERR("BMP invalido"); w=(int)im_le32(d+18);h=(int)im_le32(d+22);bpp=im_le16(d+28);comp=(int)im_le32(d+30);nc=im_le32(d+46); }
  if(h<0){h=-h;top=1;} if(comp!=0&&comp!=3)return IM_ERR("BMP comprimido (RLE) nao suportado"); if(bpp!=1&&bpp!=4&&bpp!=8&&bpp!=16&&bpp!=24&&bpp!=32)return IM_ERR("BMP: profundidade nao suportada");
  u32 rm=0xFF0000,gm=0xFF00,bm=0xFF; if(bpp==16){rm=0x7C00;gm=0x3E0;bm=0x1F;} if(comp==3){ if(dib>=52){rm=im_le32(d+54);gm=im_le32(d+58);bm=im_le32(d+62);} else if(n>=66){rm=im_le32(d+54);gm=im_le32(d+58);bm=im_le32(d+62);} }
  u32 pal[256]; u32 pn=bpp<=8?(nc?nc:(1u<<bpp)):0; if(pn>256)pn=256; u32 po=14+dib;
  if(bpp<=8){ if(po+pn*pe>n)return IM_ERR("BMP invalido"); for(u32 i=0;i<pn;i++)pal[i]=IM_RGB(d[po+i*pe+2],d[po+i*pe+1],d[po+i*pe]); for(u32 i=pn;i<256;i++)pal[i]=0xFF000000; }
  if(im_new(o,w,h))return -1; u32 stride=((u32)w*bpp+31)/32*4; if(off>n||stride*(u32)h>n-off){ im_free(o->px,(u32)w*h*4);o->px=0; return IM_ERR("BMP truncado"); }
  for(int y=0;y<h;y++){ const u8*row=d+off+(u32)(top?y:h-1-y)*stride; u32*dst=o->px+(u32)y*w;
    for(int x=0;x<w;x++){ u32 c;
      if(bpp==24)c=IM_RGB(row[3*x+2],row[3*x+1],row[3*x]);
      else if(bpp==32){ u32 v=im_le32(row+4*x); int s; c=comp==3?IM_RGB(im_bmpch(v,rm,&s),im_bmpch(v,gm,&s),im_bmpch(v,bm,&s)):IM_RGB(row[4*x+2],row[4*x+1],row[4*x]); }
      else if(bpp==16){ u32 v=row[2*x]|(u32)row[2*x+1]<<8; int s; c=IM_RGB(im_bmpch(v,rm,&s),im_bmpch(v,gm,&s),im_bmpch(v,bm,&s)); }
      else{ int b=x*bpp; c=pal[(row[b>>3]>>(8-bpp-(b&7)))&((1<<bpp)-1)]; }
      dst[x]=c; } }
  return 0; }

// ===================== TGA =====================
static int im_tga_ok(const u8*d,u32 n){ if(n<18)return 0; int cm=d[1],t=d[2],bpp=d[16]; if(cm>1)return 0; if(!(t==1||t==2||t==3||t==9||t==10||t==11))return 0;
  if(!(bpp==8||bpp==15||bpp==16||bpp==24||bpp==32))return 0; if((t==1||t==9)&&(!cm||bpp!=8))return 0; if(im_le16(d+12)==0||im_le16(d+14)==0)return 0; return 1; }
static int im_tga(const u8*d,u32 n,im_t*o){
  int idl=d[0],cm=d[1],t=d[2],cs=im_le16(d+3),cl=im_le16(d+5),cb=d[7],w=im_le16(d+12),h=im_le16(d+14),bpp=d[16],desc=d[17]; int rle=t>=9,Bp=(bpp+7)/8;
  u32 p=18+idl; const u8*cmap=d+p; int ce=(cb+7)/8; if(cm)p+=(u32)cl*ce; if(p>n)return IM_ERR("TGA truncado"); if(cm&&(ce<2||ce>4))return IM_ERR("TGA invalido");
  if(im_new(o,w,h))return -1; u32 tot=(u32)w*h; u8*raw=(u8*)im_alloc(tot*Bp+4); if(!raw){im_free(o->px,tot*4);o->px=0;return IM_ERR("sem memoria");}
  u32 op=0; if(!rle){ u32 need=tot*Bp; if(p+need>n)need=n-p; memcpy(raw,d+p,need); }
  else while(op<tot&&p<n){ int hd=d[p++]; int c=(hd&127)+1; if(hd&128){ if(p+Bp>n)break; for(int i=0;i<c&&op<tot;i++){ memcpy(raw+(u32)op*Bp,d+p,Bp); op++; } p+=Bp; } else{ for(int i=0;i<c&&op<tot;i++){ if(p+Bp>n)break; memcpy(raw+(u32)op*Bp,d+p,Bp); p+=Bp; op++; } } }
  int ab=desc&15; for(int y=0;y<h;y++){ const u8*row=raw+(u32)((desc&0x20)?y:h-1-y)*w*Bp; u32*dst=o->px+(u32)y*w;
    for(int x=0;x<w;x++){ const u8*q=row+x*Bp; u32 c;
      if(t==1||t==9){ int ix=q[0]-cs; if(ix<0||ix>=cl)c=0xFF000000; else{ const u8*e=cmap+ix*ce; if(ce==2){ u32 v=e[0]|(u32)e[1]<<8; c=IM_RGB(((v>>10)&31)*255/31,((v>>5)&31)*255/31,(v&31)*255/31); } else c=IM_RGB(e[2],e[1],e[0]); } }
      else if(t==3||t==11){ c=IM_RGB(q[0],q[0],q[0]); if(Bp==2&&ab)c=(u32)q[1]<<24|(c&0xFFFFFF); }
      else if(Bp==2){ u32 v=q[0]|(u32)q[1]<<8; c=IM_RGB(((v>>10)&31)*255/31,((v>>5)&31)*255/31,(v&31)*255/31); }
      else if(Bp==3)c=IM_RGB(q[2],q[1],q[0]); else c=ab?((u32)q[3]<<24|(u32)q[2]<<16|(u32)q[1]<<8|q[0]):IM_RGB(q[2],q[1],q[0]);
      dst[x]=c; } }
  im_free(raw,tot*Bp+4); return 0; }

// ===================== PNM (P1..P6) =====================
static int im_pnum(const u8*d,u32 n,u32*p){ while(*p<n){ if(d[*p]=='#'){ while(*p<n&&d[*p]!='\n')(*p)++; } else if(d[*p]==' '||d[*p]=='\t'||d[*p]=='\n'||d[*p]=='\r')(*p)++; else break; }
  int v=0,ok=0; while(*p<n&&d[*p]>='0'&&d[*p]<='9'){ v=v*10+(d[*p]-'0'); (*p)++; ok=1; if(v>1000000)break; } return ok?v:-1; }
static int im_pnm(const u8*d,u32 n,im_t*o){ int k=d[1]-'0'; u32 p=2; int w=im_pnum(d,n,&p),h=im_pnum(d,n,&p),mv=1; if(k!=1&&k!=4)mv=im_pnum(d,n,&p);
  if(w<=0||h<=0||mv<=0||mv>65535)return IM_ERR("PNM invalido"); if(im_new(o,w,h))return -1; if(k>=4){ if(p<n)p++; }
  int ch=(k==3||k==6)?3:1; for(u32 i=0;i<(u32)w*h;i++){ int v[3]={0,0,0};
    for(int c=0;c<ch;c++){ if(k<=3){ v[c]=im_pnum(d,n,&p); if(v[c]<0)v[c]=0; }
      else if(k==4){ u32 rb=((u32)w+7)/8,x=i%w,y=i/w; u32 bi=p+y*rb+x/8; v[c]=bi<n?!((d[bi]>>(7-x%8))&1):0; }
      else if(mv>255){ if(p+1<n)v[c]=d[p]<<8|d[p+1]; p+=2; } else{ if(p<n)v[c]=d[p]; p++; } }
    if(k==1)v[0]=v[0]?0:1; if(k==1||k==4){ int g=v[0]?255:0; o->px[i]=IM_RGB(g,g,g); continue; }
    for(int c=0;c<ch;c++){ v[c]=v[c]>mv?mv:v[c]; v[c]=v[c]*255/mv; } if(ch==1)v[1]=v[2]=v[0]; o->px[i]=IM_RGB(v[0],v[1],v[2]); }
  return 0; }

// ===================== QOI =====================
static int im_qoi(const u8*d,u32 n,im_t*o){ if(n<22)return IM_ERR("QOI invalido"); int w=(int)im_be32(d+4),h=(int)im_be32(d+8); if(im_new(o,w,h))return -1;
  u32 idx[64]; memset(idx,0,sizeof idx); int r=0,g=0,b=0,a=255,run=0; u32 p=14,tot=(u32)w*h,end=n-8;
  for(u32 i=0;i<tot;i++){ if(run>0)run--; else if(p<end){ int b1=d[p++];
      if(b1==0xFE){r=d[p];g=d[p+1];b=d[p+2];p+=3;} else if(b1==0xFF){r=d[p];g=d[p+1];b=d[p+2];a=d[p+3];p+=4;}
      else if((b1&0xC0)==0){ u32 c=idx[b1]; a=c>>24;r=(c>>16)&255;g=(c>>8)&255;b=c&255; }
      else if((b1&0xC0)==0x40){ r=(r+((b1>>4)&3)-2)&255; g=(g+((b1>>2)&3)-2)&255; b=(b+(b1&3)-2)&255; }
      else if((b1&0xC0)==0x80){ int b2=d[p++],vg=(b1&0x3F)-32; r=(r+vg-8+((b2>>4)&15))&255; g=(g+vg)&255; b=(b+vg-8+(b2&15))&255; }
      else run=b1&0x3F;
      idx[(r*3+g*5+b*7+a*11)%64]=(u32)a<<24|(u32)r<<16|(u32)g<<8|b; }
    o->px[i]=(u32)a<<24|(u32)r<<16|(u32)g<<8|b; }
  return 0; }

// ===================== entrada unica =====================
static int im_decode(const u8*d,u32 n,im_t*o){ o->px=0;o->w=o->h=0; im_er="formato nao suportado";
  if(n<12)return IM_ERR("arquivo muito pequeno");
  if(d[0]==0x89&&d[1]=='P'&&d[2]=='N'&&d[3]=='G')return im_png(d,n,o);
  if(d[0]==0xFF&&d[1]==0xD8)return im_jpg(d,n,o);
  if(d[0]=='G'&&d[1]=='I'&&d[2]=='F'&&d[3]=='8')return im_gif(d,n,o);
  if(d[0]=='B'&&d[1]=='M')return im_bmp(d,n,o);
  if(d[0]=='q'&&d[1]=='o'&&d[2]=='i'&&d[3]=='f')return im_qoi(d,n,o);
  if(d[0]=='P'&&d[1]>='1'&&d[1]<='6'&&(d[2]==' '||d[2]=='\n'||d[2]=='\r'||d[2]=='\t'))return im_pnm(d,n,o);
  if(im_tga_ok(d,n))return im_tga(d,n,o);
  if(n>12&&d[0]=='R'&&d[1]=='I'&&d[2]=='F'&&d[3]=='F'&&d[8]=='W'&&d[9]=='E'&&d[10]=='B'&&d[11]=='P')return IM_ERR("WebP nao suportado");
  return -1; }
