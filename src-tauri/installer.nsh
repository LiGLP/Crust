; Beim Deinstallieren auch die Anmeldung als Browser entfernen (shell_win.rs, default_browser_set)
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\CrustURL"
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Crust"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Crust"
!macroend
