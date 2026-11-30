; Crochets de l'installateur NSIS de Pointo (bundle > windows > nsis > installerHooks).

; Icône dédiée des fichiers .pointo (installée à côté de Pointo, ressource du paquet), puis
; l'Explorateur est prévenu pour rafraîchir les icônes sans attendre un redémarrage.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\Pointo.Fichier\DefaultIcon" "" "$\"$INSTDIR\pointo-fichier.ico$\",0"
  ; SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)"
!macroend
