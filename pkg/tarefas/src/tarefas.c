// ---- Gerenciador de Tarefas: Aplicativos (janelas do rx), Processos (/proc/tasks), Desempenho (historico) e Rede ----
typedef struct{int pid,ppid,uid;char st;char name[20];}Pr;
static Pr pr[64]; static int npr,nthr; static u8 mh[60],ph[60]; static char tmsg[40]; static u32 lt,li,ram_u,ram_t; static int cpu; // CPU%: delta de /proc/stat; RAM fisica em MB
static int cpu_pct(u32 dt,u32 di){ if(!dt)return 0; if(di>dt)di=dt; return (int)(((dt-di)*100+dt/2)/dt); }
static int pint(const char**p){ while(**p==' ')(*p)++; int v=0; while(**p>='0'&&**p<='9'){ if(v<100000000)v=v*10+(**p-'0'); (*p)++; } return v; }
static void tasks_refresh(int tab){ static char tb[6144]; rdfile("/proc/tasks",tb,sizeof tb); npr=nthr=0; const char*p=tb; while(*p&&*p!='\n')p++;
  while(*p=='\n'){ p++; if(!*p)break; int tid=pint(&p),tg=pint(&p),pp=pint(&p),ui=pint(&p); pint(&p); while(*p==' ')p++; char st=*p; while(*p&&*p!=' ')p++; while(*p==' ')p++;
    char nm[20]; int n=0; while(*p&&*p!=' '&&*p!='\n'&&n<19)nm[n++]=*p++; nm[n]=0; while(*p&&*p!='\n')p++;
    nthr++; if(tid==tg&&npr<64){ Pr*q=&pr[npr++]; q->pid=tg;q->ppid=pp;q->uid=ui;q->st=st;scpy(q->name,nm,20); } }
  rdfile("/proc/meminfo",tb,sizeof tb); u32 mt=kbf(tb,"MemTotal")/1024,mf=kbf(tb,"FramesFree")/1024; ram_t=mt; ram_u=mt>mf?mt-mf:0; int pc=mt?(int)(ram_u*100/mt):0; if(pc>100)pc=100;
  rdfile("/proc/stat",tb,sizeof tb); { u32 t=kbf(tb,"ticks"),i=kbf(tb,"idle"),dt=t-lt; if(lt&&dt>0&&dt<=20000)cpu=cpu_pct(dt,i-li); lt=t; li=i; if(cpu>100)cpu=100; }
  memmove(mh,mh+1,59); mh[59]=pc; memmove(ph,ph+1,59); ph[59]=cpu; if(tab>=2)cfg_load(); }
static const char*const tab_n[4]={"Aplicativos","Processos","Desempenho","Rede"};
static int wlist(int*ix){ int n=0; for(int i=0;i<MAXW;i++)if(ws[i].used)ix[n++]=i; return n; }
static void tcol(int x,int y,const char*s,int maxc,u32 c){ char t[40]; if(maxc<1)return; scpy(t,s,maxc+1<40?maxc+1:40); text(x,y,t,c,-1,1); }
static void graph(int x,int y,int w,int h,const u8*d){ fill(x,y,w,h,0x23272e); for(int g=1;g<4;g++)fill(x,y+h*g/4,w,1,0x2f343c); int bw=(w-8)/60; if(bw<1)bw=1;
  for(int i=0;i<60;i++){ int hh=d[i]*(h-8)/100; if(hh>0)fill(x+4+i*(w-8)/60,y+h-4-hh,bw,hh,acc); } box(x,y,w,h,0x4a515c); }
static void dtasks(Win*w,int cx,int cy,int cw,int ch){ int tab=w->ti; if(tab<0||tab>3)tab=0; char a[16],b[16]; int ix[MAXW],nw=wlist(ix);
  fill(cx,cy,cw,ch,0x2b2f36);
  for(int i=0;i<4;i++){ int x=cx+8+i*100; rbox(x,cy+6,96,24,i==tab?0x363b44:0x23272e); if(i==tab)fill(x+8,cy+28,80,2,acc); text(x+(96-txw(tab_n[i]))/2,cy+11,tab_n[i],i==tab?0xffffff:0x9aa3ad,-1,1); }
  int ly=cy+36,lh=ch-36-60,by=cy+ch-52,vis=(lh-20)/20,bx=cx+cw-8;
  if(tab<2){ fill(cx+8,ly,cw-16,lh,0x363b44); fill(cx+8,ly,cw-16,20,0x23272e);
    if(tab==0){ text(cx+16,ly+2,"Tarefa",0xb0b8c2,-1,1); text(cx+cw-140,ly+2,"Status",0xb0b8c2,-1,1);
      for(int r=0;r<vis;r++){ int k=ttop+r; if(k>=nw)break; int y=ly+20+r*20; Win*q=&ws[ix[k]]; if(k==tsel)fill(cx+8,y,cw-16,20,acc); icon(cx+14,y+2,wicon(q->type)); tcol(cx+34,y+2,q->title,(cw-200)/8,0xe6e6e6);
        text(cx+cw-140,y+2,q->min?"Minimizada":(ix[k]==focus?"Em foco":"Executando"),k==tsel?0xffffff:0x9aa3ad,-1,1); }
      abtn(bx-110,by,110,26,"Nova tarefa",0); abtn(bx-242,by,124,26,"Alternar para",0); abtn(bx-390,by,140,26,"Finalizar tarefa",0); }
    else { text(cx+16,ly+2,"Nome",0xb0b8c2,-1,1); text(cx+cw-330,ly+2,"PID",0xb0b8c2,-1,1); text(cx+cw-270,ly+2,"Usuario",0xb0b8c2,-1,1); text(cx+cw-190,ly+2,"PPID",0xb0b8c2,-1,1); text(cx+cw-120,ly+2,"Estado",0xb0b8c2,-1,1);
      for(int r=0;r<vis;r++){ int k=ttop+r; if(k>=npr)break; int y=ly+20+r*20; Pr*q=&pr[k]; u32 c=pr[k].pid==tselpid?0xffffff:0xe6e6e6; if(q->pid==tselpid)fill(cx+8,y,cw-16,20,acc);
        tcol(cx+16,y+2,q->name,(cw-360)/8,c); text(cx+cw-330,y+2,utoa(q->pid,a),c,-1,1); text(cx+cw-270,y+2,q->uid?utoa(q->uid,b):"root",c,-1,1); text(cx+cw-190,y+2,(q->ppid>0&&q->ppid<100000)?utoa(q->ppid,a):"-",c,-1,1);
        text(cx+cw-120,y+2,q->st=='Z'?"Encerrado":q->st=='S'?"Aguardando":"Executando",c,-1,1); }
      abtn(bx-160,by,160,26,"Finalizar processo",0); } }
  else if(tab==2){ int bw=(cw-32)/2; char t[40]; scpy(t,"Uso de memoria  ",40); scat(t,utoa(mh[59],a),40); scat(t,"%",40); text(cx+8,cy+38,t,0xe6e6e6,-1,1); { char c[40]; scpy(c,"Uso de CPU  ",40); scat(c,utoa(cpu,a),40); scat(c,"%",40); text(cx+24+bw,cy+38,c,0xe6e6e6,-1,1); }
    graph(cx+8,cy+56,bw,100,mh); graph(cx+24+bw,cy+56,bw,100,ph); int y=cy+170; grp(cx+8,y,cw-16,5);
    crow(cx+8,y,cw-16,0,"Processos",utoa(npr,a)); crow(cx+8,y,cw-16,1,"Tarefas (threads)",utoa(nthr,a)); crow(cx+8,y,cw-16,2,"Janelas abertas",utoa(nw,a)); crow(cx+8,y,cw-16,3,"Tempo ligado",i_up); { char m[40]; scpy(m,utoa(ram_u,a),40); scat(m," MB de ",40); scat(m,utoa(ram_t,b),40); scat(m," MB",40); crow(cx+8,y,cw-16,4,"Memoria fisica em uso",m); } }
  else { grp(cx+8,cy+40,cw-16,8); int y=cy+40,x=cx+8,ww=cw-16; crow(x,y,ww,0,"Wi-Fi",i_wst); crow(x,y,ww,1,"Rede sem fio",i_ssid); crow(x,y,ww,2,"Endereco IP",i_ip); crow(x,y,ww,3,"Mascara",i_mask);
    crow(x,y,ww,4,"Gateway",i_gw); crow(x,y,ww,5,"DNS",i_dns); crow(x,y,ww,6,"MAC (eth0)",i_mac); crow(x,y,ww,7,"DHCP",i_dhcp); }
  fill(cx,cy+ch-22,cw,22,0x23272e); char s[60]; scpy(s,"CPU: ",60); scat(s,utoa(cpu,a),60); scat(s,"%   RAM: ",60); scat(s,utoa(ram_u,a),60); scat(s,"/",60); scat(s,utoa(ram_t,b),60); scat(s," MB   Proc: ",60); scat(s,utoa(npr,a),60);
  text(cx+10,cy+ch-19,s,0x9aa3ad,-1,1); if(tmsg[0])text(cx+cw-10-txw(tmsg),cy+ch-19,tmsg,0xffd27f,-1,1); }
static void tasks_click(int wi,int cx,int cy,int cw,int ch){ Win*w=&ws[wi]; int tab=w->ti,ix[MAXW],nw=wlist(ix);
  for(int i=0;i<4;i++)if(IN(cx+8+i*100,cy+6,96,24)){ w->ti=i; tsel=-1; tselpid=-1; ttop=0; tmsg[0]=0; tasks_refresh(i); wdamage(wi); return; }
  int ly=cy+36,lh=ch-36-60,by=cy+ch-52,bx=cx+cw-8; tmsg[0]=0;
  if(tab<2&&IN(cx+8,ly+20,cw-16,lh-20)){ int k=ttop+(my-ly-20)/20; if(tab==0){ if(k<nw)tsel=k; } else if(k<npr)tselpid=pr[k].pid; }
  if(tab==0){ if(IN(bx-110,by,110,26)){ add_win(T_TERM); damage(0,H-PH,W,PH); }
    else if(IN(bx-242,by,124,26)&&tsel>=0&&tsel<nw){ int j=ix[tsel]; ws[j].min=0; set_focus(j); wdamage(j); damage(0,H-PH,W,PH); }
    else if(IN(bx-390,by,140,26)&&tsel>=0&&tsel<nw){ int j=ix[tsel]; close_win(j); tsel=-1; damage(0,H-PH,W,PH); } }
  else if(tab==1&&IN(bx-160,by,160,26)){ if(tselpid<=1||tselpid==(int)S0(20))scpy(tmsg,"Processo protegido",40); else if(S2(37,tselpid,9)<0)scpy(tmsg,"Nao foi possivel finalizar",40); else scpy(tmsg,"Processo finalizado",40); tselpid=-1; tasks_refresh(1); }
  wdamage(wi); }
