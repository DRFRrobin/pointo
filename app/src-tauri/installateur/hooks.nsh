; Crochets de l'installateur NSIS de Pointo (bundle > windows > nsis > installerHooks).
;
; Ce fichier est inclus par le modèle de Tauri juste après MUI2.nsh et avant ses propres réglages
; de l'interface : les `!define MUI_*` ci-dessous habillent donc l'assistant (images dans
; tauri.conf.json, bundle > windows > nsis > headerImage et sidebarImage). Les textes viennent de
; English.nsh et French.nsh (chaînes `pointo*`), lus plus tard : ils peuvent utiliser ${PRODUCTNAME} et ${VERSION}.

; Bandeau des pages intérieures : image à droite, le titre et le sous-titre restent à gauche.
!define MUI_HEADERIMAGE_RIGHT
; Demander confirmation avant d'abandonner l'installation.
!define MUI_ABORTWARNING

; Page d'accueil (la première page MUI_PAGE_WELCOME du modèle consomme ces réglages).
!define MUI_WELCOMEPAGE_TITLE "$(pointoAccueilTitre)"
!define MUI_WELCOMEPAGE_TITLE_3LINES
!define MUI_WELCOMEPAGE_TEXT "$(pointoAccueilTexte)"

; Page de dossier : texte d'introduction.
!define MUI_DIRECTORYPAGE_TEXT_TOP "$(pointoDossierTexte)"

; Page de fin : titre, texte, case « Lancer Pointo » et lien vers le site. Le modèle garde la case
; « raccourci sur le Bureau » (texte : chaîne createDesktop de French.nsh).
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_FINISHPAGE_TITLE "$(pointoFinTitre)"
  !define MUI_FINISHPAGE_TITLE_3LINES
  !define MUI_FINISHPAGE_TEXT "$(pointoFinTexte)"
  !define MUI_FINISHPAGE_RUN_TEXT "$(pointoFinLancer)"
  !define MUI_FINISHPAGE_LINK "$(pointoFinLien)"
  !define MUI_FINISHPAGE_LINK_LOCATION "https://drfrrobin.github.io/pointo/"
  !define MUI_FINISHPAGE_LINK_COLOR "1d3bd1"
!macroend

; Icône dédiée des fichiers .pointo (installée à côté de Pointo, ressource du paquet), puis
; l'Explorateur est prévenu pour rafraîchir les icônes sans attendre un redémarrage.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\Pointo.Fichier\DefaultIcon" "" "$\"$INSTDIR\pointo-fichier.ico$\",0"
  ; SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)"
!macroend

; Désinstallation (pas une mise à jour) : le nom déclaré pour les rappels d'échéances
; (src/rappels.rs) est retiré.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\fr.pointo.app"
  ${EndIf}
!macroend
