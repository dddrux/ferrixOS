static int app_init(Win*w,int type){
  if(type==T_INST){ w->w=530+4;w->h=TH+340;scpy(w->title,"Instalador",24);iopen();return 0; }
  if(type==T_NOTES){ int t=slot(type,2); if(t<0){pend=0;return -1;} w->ti=t; w->w=520;w->h=TH+330; Note*N=&nt[t]; if(pend){scpy(N->path,pend,96);pend=0;} else {scpy(N->path,home_(),96);scat(N->path,"/notas.txt",96);} note_load(N); note_title(w); }
  else if(type==T_TASKS){ w->w=560; w->h=TH+380; scpy(w->title,"Gerenciador de Tarefas",24); tasks_refresh(0); }
  else if(type==T_APPEAR){ w->w=600; w->h=TH+456; scpy(w->title,"Ajustes",24); cfg_load(); }
  else if(type==T_CALC){ int t=slot(type,2); if(t<0)return -1; w->ti=t; w->w=240;w->h=TH+256; scpy(w->title,"Calculadora",24); Calc*c=&cl[t]; memset(c,0,sizeof*c); scpy(c->ent,"0",16); c->fresh=1; }
  else { int t=slot(type,3); if(t<0)return -1; w->ti=t; w->w=W<760?W-40:700;w->h=H-PH<TH+450?H-PH-20:TH+430; scpy(w->title,"Rnemo",24); Fm*f=&fm[t]; memset(f,0,sizeof*f); scpy(f->path,home_(),96); fm_load(f); }
  return 0; }
static void app_key(int wi,int code){ Win*w=&ws[wi]; int ty=w->type;
  if(ty==T_NOTES){ Note*N=&nt[w->ti]; int cols=ncols(w),rows=nrows(w),R,C; nxy(N,cols,N->cur,&R,&C); int ch=kchar(code),j;
    if(ctrl){ if(ch=='s'||ch=='S'){note_save(N); S0(36);} }
    else if(code==28)note_ins(N,'\n'); else if(code==14)note_del(N,N->cur-1); else if(code==111)note_del(N,N->cur);
    else if(code==105){if(N->cur>0)N->cur--;} else if(code==106){if(N->cur<N->n)N->cur++;}
    else if(code==103||code==108||code==104||code==109){ int d=code==103?-1:code==108?1:code==104?-rows:rows; j=nmove(N,cols,R+d,C); if(j>=0)N->cur=j; }
    else if(code==102){j=nmove(N,cols,R,0);if(j>=0)N->cur=j;} else if(code==107){j=nmove(N,cols,R,9999);if(j>=0)N->cur=j;}
    else if(ch>=32&&ch<127)note_ins(N,ch);
    note_title(w); note_vis(w); damage(0,H-PH,W,PH); }
  else if(ty==T_CALC){ int ch=kchar(code),k=0; static const char kp[]="789-456+1230.";
    if(code>=71&&code<=83)k=kp[code-71]; else if(code==55)k='*'; else if(code==98)k='/'; else if(code==96||code==28)k='='; else if(code==14)k='<'; else if(code==1)k='C';
    else if(ch>='0'&&ch<='9')k=ch; else if(ch=='.'||ch==',')k='.'; else if(ch=='+'||ch=='-'||ch=='*'||ch=='/'||ch=='=')k=ch; else if(ch=='x'||ch=='X')k='*'; else if(ch=='c'||ch=='C')k='C';
    if(k)cpress(&cl[w->ti],k); }
  else { Fm*f=&fm[w->ti]; fm_geo(f,w->w-4,w->h-TH-2); int cs=f->cols,rows=f->vr*cs;
    if(code!=111)f->arm=-1;
    if(f->ren){ fm_ren_key(f,code); wdamage(wi); return; }
    if(alt&&(code==105||code==106))fm_hist(f,code==105?-1:1); else if(code==61){ f->sortk=(f->sortk+1)%3; fm_resort(f); } else if(ctrl&&kchar(code)=='h'){ f->hid=!f->hid; fm_load(f); scpy(f->st,f->hid?"mostrando ocultos":"ocultos escondidos",40); } else if(ctrl&&kchar(code)=='a'){ if(f->ne)f->sel=0; }
    else if(code==60)fm_ren(f); else if(code==108){ if(f->sel<0)f->sel=f->ne?0:-1; else if(f->sel+cs<f->ne)f->sel+=cs; } else if(code==103&&f->sel-cs>=0)f->sel-=cs; else if(code==106&&f->sel<f->ne-1)f->sel++; else if(code==105&&f->sel>0)f->sel--;
    else if(ctrl&&kchar(code)=='1')f->view=0; else if(ctrl&&kchar(code)=='2')f->view=1;
    else if(code==109){f->sel+=rows; if(f->sel>=f->ne)f->sel=f->ne-1;} else if(code==104){f->sel-=rows; if(f->sel<0)f->sel=f->ne?0:-1;}
    else if(code==102)f->sel=f->ne?0:-1; else if(code==107)f->sel=f->ne-1;
    else if(code==28&&f->sel>=0)fm_open(f,f->sel); else if(code==14)fm_cd(f,".."); else if(code==111)fm_del(f); else if(code==63)fm_load(f); else if(ctrl&&kchar(code)=='n')fm_mkdir(f); else if(ctrl&&kchar(code)=='c')fm_clip(f,0); else if(ctrl&&kchar(code)=='x')fm_clip(f,1); else if(ctrl&&kchar(code)=='v')fm_paste(f);
    else if(!ctrl&&!alt&&kchar(code)>32&&kchar(code)<127)fm_ta(f,kchar(code));   // busca incremental: digitar o comeco do nome pula para ele
    fm_follow_sel(f); }
  wdamage(wi); }
