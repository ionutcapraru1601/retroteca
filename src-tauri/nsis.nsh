; Adaugă „Instalează cu Retroteca” în meniul de click dreapta, fără să schimbe programele implicite.
!macro RETRO_VERB EXT
  ${If} $LANGUAGE == 1048
    WriteRegStr SHCTX "Software\Classes\SystemFileAssociations\${EXT}\shell\Retroteca" "" "Instalează cu Retroteca"
  ${Else}
    WriteRegStr SHCTX "Software\Classes\SystemFileAssociations\${EXT}\shell\Retroteca" "" "Install with Retroteca"
  ${EndIf}
  WriteRegStr SHCTX "Software\Classes\SystemFileAssociations\${EXT}\shell\Retroteca" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe"
  WriteRegStr SHCTX "Software\Classes\SystemFileAssociations\${EXT}\shell\Retroteca\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend
!macro RETRO_EACH DO
  !insertmacro ${DO} ".exe"
  !insertmacro ${DO} ".com"
  !insertmacro ${DO} ".msi"
  !insertmacro ${DO} ".iso"
  !insertmacro ${DO} ".cue"
  !insertmacro ${DO} ".img"
  !insertmacro ${DO} ".ima"
  !insertmacro ${DO} ".zip"
  !insertmacro ${DO} ".tap"
  !insertmacro ${DO} ".tzx"
  !insertmacro ${DO} ".z80"
  !insertmacro ${DO} ".d64"
  !insertmacro ${DO} ".t64"
  !insertmacro ${DO} ".prg"
  !insertmacro ${DO} ".crt"
!macroend
!macro RETRO_UNVERB EXT
  DeleteRegKey SHCTX "Software\Classes\SystemFileAssociations\${EXT}\shell\Retroteca"
!macroend
!macro NSIS_HOOK_POSTINSTALL
  !insertmacro RETRO_EACH RETRO_VERB
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro RETRO_EACH RETRO_UNVERB
!macroend
