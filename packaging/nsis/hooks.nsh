; NSIS installer hooks for অরুণ : ARUN

!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove Start with Windows autostart entry if user enabled it
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ARUN"
  ClearErrors
!macroend
