; Creates the videos folder next to Salokino.exe, where testers drop videos.
; The uninstaller leaves it, and the videos in it, in place.
!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "$INSTDIR\videos"
!macroend
