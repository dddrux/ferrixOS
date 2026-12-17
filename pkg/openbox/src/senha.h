// Caixa de senha do Wi-Fi: estado puro (testado em tests/senha_test.c). Senha WPA2: 8 a 63 caracteres ASCII.
static struct { int on,n; char ssid[34],pw[64]; } sn;
static void sn_open(const char*s){ int i=0; while(s[i]&&i<33){sn.ssid[i]=s[i];i++;} sn.ssid[i]=0; sn.n=0; sn.pw[0]=0; sn.on=1; }
static void sn_close(void){ for(int i=0;i<64;i++)sn.pw[i]=0; sn.n=0; sn.on=0; }
// 0 nada, 1 redesenhar, 2 enviar, 3 cancelar
static int sn_key(int code,int ch){
  if(code==1)return 3; if(code==28||code==96)return sn.n>=8?2:0;
  if(code==14){ if(!sn.n)return 0; sn.pw[--sn.n]=0; return 1; }
  if(ch<32||ch>126||sn.n>=63)return 0; sn.pw[sn.n++]=ch; sn.pw[sn.n]=0; return 1; }
// "connect\t<ssid>\t<senha>\n" (o mesmo formato de /proc/wifi)
static void sn_cmd(char*o){ const char*p[3]={"connect\t",sn.ssid,sn.pw}; for(int k=0;k<3;k++){ for(const char*s=p[k];*s;)*o++=*s++; if(k==1)*o++='\t'; } *o++='\n'; *o=0; }
