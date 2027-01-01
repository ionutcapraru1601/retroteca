// Ajutorul Retroteca din Windows 95/98. Aplicația îl pune în C:\RETRO și îl pornește prin WIN.INI.
// Citește C:\RETRO\JOB.INI, rulează programul, așteaptă toți copiii lui, apoi închide Windows.
// Fără bibliotecă C: numai funcții care există în primul Windows 95.
#include <windows.h>
#include <tlhelp32.h>

#define INI "C:\\RETRO\\JOB.INI"
#define MAXP 512
#pragma function(memset, memcpy)
void *memset(void *d, int c, size_t n) { char *p = d; while (n--) *p++ = (char)c; return d; }
void *memcpy(void *d, const void *s, size_t n) { char *p = d; const char *q = s; while (n--) *p++ = *q++; return d; }

static DWORD before[MAXP], ours[MAXP];
static int nbefore, nours;

static int has(const DWORD *v, int n, DWORD x) { while (n--) if (v[n] == x) return 1; return 0; }
static void get(const char *k, char *out, int n) { GetPrivateProfileStringA("job", k, "", out, n, INI); }
static void put(const char *k, const char *v) { WritePrivateProfileStringA("job", k, v, INI); WritePrivateProfileStringA(0, 0, 0, INI); }

// Servicii pe care Windows le lasă pornite după un joc.
static int service(const char *path) {
  static const char *const no[] = {"DDHELP.EXE", "RPCSS.EXE", "SPOOL32.EXE", "PSTORES.EXE", "TAPISRV.EXE", "MSTASK.EXE", "MMTASK.TSK", "SYSTRAY.EXE", "RNAAPP.EXE", "WMIEXE.EXE", "DPLAYSVR.EXE", 0};
  const char *f = path, *p;
  int i;
  for (p = path; *p; p++) if (*p == '\\') f = p + 1;
  for (i = 0; no[i]; i++) if (!lstrcmpiA(f, no[i])) return 1;
  return 0;
}

// Ține minte copiii programului și spune câți mai trăiesc.
static int alive(int first) {
  static PROCESSENTRY32 v[MAXP];
  int n = 0, i, j, grew, live = 0;
  HANDLE s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
  PROCESSENTRY32 e;
  e.dwSize = sizeof e;
  if (s == INVALID_HANDLE_VALUE) return 1;
  if (Process32First(s, &e)) do { if (n < MAXP) v[n++] = e; e.dwSize = sizeof e; } while (Process32Next(s, &e));
  CloseHandle(s);
  if (first) {
    for (i = 0; i < n; i++) before[nbefore++] = v[i].th32ProcessID;
    return 0;
  }
  do {
    grew = 0;
    for (i = 0; i < n; i++) {
      DWORD id = v[i].th32ProcessID, up = v[i].th32ParentProcessID;
      int orphan = 1;
      if (has(ours, nours, id) || has(before, nbefore, id) || service(v[i].szExeFile)) continue;
      for (j = 0; j < n; j++) if (v[j].th32ProcessID == up) orphan = 0;
      // Un program nou al cărui părinte a murit între două priviri este tot al nostru.
      if ((has(ours, nours, up) || orphan) && nours < MAXP) { ours[nours++] = id; grew = 1; }
    }
  } while (grew);
  for (i = 0; i < n; i++) live += has(ours, nours, v[i].th32ProcessID);
  return live;
}

static void set_dword(HKEY root, const char *path, const char *name, DWORD val) {
  HKEY k;
  DWORD d;
  if (RegCreateKeyExA(root, path, 0, 0, 0, KEY_ALL_ACCESS, 0, &k, &d)) return;
  RegSetValueExA(k, name, 0, REG_DWORD, (BYTE *)&val, 4);
  RegCloseKey(k);
}

// „?:\SETUP.EXE” devine litera unității CD pe care se află fișierul.
static void find_drive(char *cmd, char *dir) {
  char f[MAX_PATH], c;
  int i;
  for (i = 0; cmd[i] && cmd[i] != ' ' && i < MAX_PATH - 1; i++) f[i] = cmd[i];
  f[i] = 0;
  if (f[0] != '?') return;
  for (c = 'D'; c <= 'Z'; c++) {
    char r[4] = {c, ':', '\\', 0};
    f[0] = c;
    if (GetDriveTypeA(r) == DRIVE_CDROM && GetFileAttributesA(f) != 0xFFFFFFFF) {
      cmd[0] = c;
      if (dir[0] == '?') dir[0] = c;
      return;
    }
  }
}

static void leave(void) {
  put("done", "1");
  Sleep(300);
  if (!ExitWindowsEx(EWX_SHUTDOWN | EWX_POWEROFF, 0)) ExitWindowsEx(EWX_SHUTDOWN, 0);
}

void __stdcall go(void) {
  static char cmd[600], dir[300], mode[16], ask[400], title[64], x[16];
  STARTUPINFOA si;
  PROCESS_INFORMATION pi;
  int quiet, install, i;
  SetErrorMode(SEM_FAILCRITICALERRORS);
  get("cmd", cmd, sizeof cmd); get("dir", dir, sizeof dir); get("mode", mode, sizeof mode);
  get("ask", ask, sizeof ask); get("title", title, sizeof title); get("started", x, sizeof x);
  if (!cmd[0]) ExitProcess(0);
  install = !lstrcmpiA(mode, "install");
  // Fără mesajul despre ora de vară și fără pornirea automată a CD-ului peste instalator.
  set_dword(HKEY_LOCAL_MACHINE, "System\\CurrentControlSet\\control\\TimeZoneInformation", "DisableAutoDaylightTimeSet", 1);
  set_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer", "NoDriveTypeAutoRun", 0xFF);
  if (x[0]) {
    // Programul a cerut repornirea Windows: nu îl pornim a doua oară.
    if (!install) ExitProcess(0);
    Sleep(6000);
  } else {
    alive(1);
    for (i = 0; i < 20 && cmd[0] == '?'; i++) { find_drive(cmd, dir); if (cmd[0] == '?') Sleep(500); }
    put("started", "1");
    memset(&si, 0, sizeof si);
    si.cb = sizeof si;
    if (!CreateProcessA(0, cmd, 0, 0, FALSE, 0, 0, dir[0] ? dir : 0, &si, &pi)) {
      wsprintfA(x, "%lu", GetLastError());
      put("error", x);
      MessageBoxA(0, cmd, title, MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST);
      ExitProcess(1);
    }
    ours[nours++] = pi.dwProcessId;
    for (quiet = 0; quiet < 12; Sleep(200)) quiet = alive(0) ? 0 : quiet + 1;
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
  }
  if (install && ask[0] && MessageBoxA(0, ask, title, MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST) != IDYES) ExitProcess(0);
  leave();
  ExitProcess(0);
}
