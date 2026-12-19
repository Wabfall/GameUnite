; GameUnite's additions to the Windows installer (bundle.windows.nsis.installerHooks).

!macro NSIS_HOOK_POSTINSTALL
  ; Prepare this PC for remote play: the firewall rules of GameUnite, the "GameUnite" app in
  ; Apollo/Sunshine and Wake-on-LAN on the wired adapters. GameUnite checks first and asks for
  ; an administrator only when one of them is missing, so an update usually asks nothing.
  nsExec::Exec '"$INSTDIR\gameunite.exe" --prepare-host'
  Pop $0
!macroend
