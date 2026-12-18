static void app_click(int wi){ Win*w=&ws[wi]; int cx=w->x+2,cy=w->y+TH,cw=w->w-4,ch=w->h-TH-2,ty=w->type;
  if(ty==T_ERR){ if(IN(cx+(cw-80)/2,cy+ch-34,80,24)){ close_win(wi); damage(0,0,W,H); } return; }
  if(ty==T_INST){ iclick(cx,cy,cw,ch); return; }
  if(ty==T_APPEAR){ appear_click(wi,cx,cy,cw,ch); return; } if(ty==T_TASKS){ tasks_click(wi,cx,cy,cw,ch); return; }
  if(ty==T_NOTES){ Note*N=&nt[w->ti]; if(my<cy+24){ int b=mx<cx+4?-1:(mx-cx-4)/28; if(b==0){ char o[96]; if((!N->dirty||!note_save(N))&&!free_name(o,home_(),"notas.txt")){ scpy(N->path,o,96); N->n=N->cur=N->top=N->dirty=N->cut=0; S0(36); } } /* Novo: salva o atual e usa nome livre */ else if(b==1)add_win(T_FILES); else if(b==2){note_save(N); S0(36);} note_title(w); damage(0,H-PH,W,PH); }
    else if(my<cy+ch-18){ int R=N->top+(my-cy-26)/16,C=(mx-cx)/8-0; int j=nmove(N,ncols(w),R<0?0:R,C<0?0:C); N->cur=j>=0?j:N->n; } }
  else if(ty==T_CALC){ for(unsigned i=0;i<sizeof cb/sizeof*cb;i++){ int bx=cx+6+cb[i].c*58,by=cy+50+cb[i].r*38,bw=54+(cb[i].s-1)*58; if(mx>=bx&&mx<bx+bw&&my>=by&&my<by+34){cpress(&cl[w->ti],cb[i].k);break;} } }
  else if(ty==T_GBA){ if(gpid<=0&&IN(cx+(cw-140)/2,cy+ch/2-8,140,28)){ int k=add_win(T_FILES); if(k>=0){ scpy(fm[ws[k].ti].st,"De 2 cliques numa ROM .gba",40); wdamage(k); } } }
  else if(ty==T_FILES){ Fm*f=&fm[w->ti]; if(f->ren){f->ren=0;f->st[0]=0;}
    if(my<cy+28){ int b=mx<cx+4?-1:(mx-cx-4)/28; if(b==0){char t[96];scpy(t,f->prev,96);if(t[0])fm_go(f,t);} else if(b==1)fm_cd(f,".."); else if(b==2)fm_go(f,home_()); else if(b==3)fm_mkdir(f); else if(b==4)fm_del(f); }
    else if(mx<cx+120){ int i=(my-cy-30)/24; if(i>=0&&i<5){ if(i==4)trash_mk(); fm_go(f,i==0?home_():i==1?"/":i==2?"/tmp":i==3?"/mnt":tdir_()); } }
    else if(my<cy+ch-18&&my>=cy+30){ int k=f->top+(my-cy-30)/20; if(k<f->ne){ long t=ms(); if(k==f->sel&&t-f->last<500){f->last=0;fm_open(f,k);} else {f->sel=k;f->last=t;f->st[0]=0;} } } }
  wdamage(wi); }
static void wheel(int v){ if(focus<0)return; Win*w=&ws[focus]; if(w->type==T_FILES){ Fm*f=&fm[w->ti]; f->top-=v*3; if(f->top>f->ne-1)f->top=f->ne-1; if(f->top<0)f->top=0; }
  else if(w->type==T_NOTES){ Note*N=&nt[w->ti]; N->top-=v*3; if(N->top<0)N->top=0; } else if(w->type==T_TASKS){ ttop-=v*3; if(ttop<0)ttop=0; } else return; wdamage(focus); }

