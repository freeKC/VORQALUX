; Installateur Windows de l'application VORQALUX (Envoyer / Recevoir), Inno Setup 6.5 ou plus récent.
; Ligne de backlog IND-I2-14. Mode d'emploi : apps/desktop/installer/README.md.
;
; Ne se compile pas seul : tools/build-windows-setup.sh --setup DOSSIER passe à ISCC
;   /DAppVersion=0.3.0        version du paquet vorqalux-desktop (cargo metadata, jamais recopiée)
;   /DAppVersionNum=0.3.0     même version, partie numérique seule (ressource VersionInfo)
;   /DStagingDir=...          dossier de préparation (tools/build-windows-setup.sh --exe)
;   /DOutputDir=...           dossier où écrire l'installateur
;
; Installation par utilisateur, sans droits d'administrateur, dans {localappdata}\Programs\VORQALUX
; ({autopf} en mode non administrateur). Aucun accès réseau, aucune télémétrie, aucun lancement au
; démarrage de Windows, aucune association de fichiers, aucune écriture dans le registre hors de
; la clé de désinstallation que tient Inno Setup.

#ifndef AppVersion
  #error AppVersion manquant : lancer tools/build-windows-setup.sh --setup DOSSIER
#endif
#ifndef AppVersionNum
  #error AppVersionNum manquant : lancer tools/build-windows-setup.sh --setup DOSSIER
#endif
#ifndef StagingDir
  #error StagingDir manquant : lancer tools/build-windows-setup.sh --setup DOSSIER
#endif
#ifndef OutputDir
  #error OutputDir manquant : lancer tools/build-windows-setup.sh --setup DOSSIER
#endif

[Setup]
; Identifiant fixe, engendré une fois le 2026-12-16 : ne JAMAIS le changer, sinon une nouvelle
; version s'installe à côté de l'ancienne au lieu de la remplacer.
AppId={{DF8606A8-2EEC-4B63-8997-5936297C0035}
AppName=VORQALUX
AppVersion={#AppVersion}
AppVerName=VORQALUX {#AppVersion}
AppPublisher=APROGSYS
AppPublisherURL=https://www.aprogsys.com
AppSupportURL=https://vorqalux.com
AppUpdatesURL=https://vorqalux.com
AppContact=helpdesk@aprogsys.com
AppCopyright=Copyright 2026 APROGSYS
VersionInfoVersion={#AppVersionNum}
VersionInfoProductVersion={#AppVersionNum}
VersionInfoProductName=VORQALUX
VersionInfoCompany=APROGSYS
VersionInfoDescription=VORQALUX Setup
VersionInfoCopyright=Copyright 2026 APROGSYS
; Par utilisateur, sans élévation. Aucune dérogation (ni /ALLUSERS ni dialogue) : l'entrée
; « Envoyer vers » et les données de l'application sont propres à l'utilisateur.
PrivilegesRequired=lowest
DefaultDirName={autopf}\VORQALUX
DisableProgramGroupPage=yes
UninstallDisplayName=VORQALUX
UninstallDisplayIcon={app}\vorqalux.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#StagingDir}\LICENSE.txt
SetupIconFile={#StagingDir}\vorqalux.ico
WizardStyle=modern
ShowLanguageDialog=auto
OutputDir={#OutputDir}
OutputBaseFilename=vorqalux-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
; Dictionnaire réduit (16 Mio) : compression possible sur un poste à peu de mémoire libre.
LZMADictionarySize=16384
SolidCompression=yes
; Ferme l'application si elle tourne pendant une mise à jour (gestionnaire de redémarrage de
; Windows), sans la relancer ensuite.
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[CustomMessages]
en.AppComment=Send and receive files with light, from a screen to a camera
fr.AppComment=Envoyer et recevoir des fichiers par la lumière, d'un écran à une caméra
en.SendToComment=Open VORQALUX on the Send screen with this file
fr.SendToComment=Ouvrir VORQALUX sur l'écran Envoyer avec ce fichier
en.ExplorerGroup=Windows Explorer:
fr.ExplorerGroup=Explorateur Windows :
en.SendToTask=Add VORQALUX to the "Send to" menu (right click on a file)
fr.SendToTask=Ajouter VORQALUX au menu « Envoyer vers » (clic droit sur un fichier)
en.DeleteDataQuestion=Also delete VORQALUX settings and interrupted receptions?%n%nReceived files are never deleted.
fr.DeleteDataQuestion=Supprimer aussi les réglages et les réceptions interrompues de VORQALUX ?%n%nLes fichiers reçus ne sont jamais supprimés.

[Tasks]
; Cochée par défaut. L'entrée ouvre l'écran Envoyer sur le fichier choisi ; l'émission ne
; commence qu'après l'avertissement de scintillement et le compte à rebours de l'application.
Name: "sendto"; Description: "{cm:SendToTask}"; GroupDescription: "{cm:ExplorerGroup}"

[Files]
Source: "{#StagingDir}\vorqalux.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\COPYRIGHT-library.html"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\VORQALUX"; Filename: "{app}\vorqalux.exe"; WorkingDir: "{app}"; Comment: "{cm:AppComment}"
; « Envoyer vers » : l'Explorateur ajoute le chemin du fichier choisi à la ligne de commande
; (vorqalux.exe FICHIER, forme courte de `vorqalux gui FICHIER`, apps/desktop/src/main.rs).
Name: "{usersendto}\VORQALUX"; Filename: "{app}\vorqalux.exe"; Comment: "{cm:SendToComment}"; Tasks: sendto

[Run]
; Interface graphique seulement (aucun fichier, donc aucune émission) ; jamais en mode silencieux.
Filename: "{app}\vorqalux.exe"; Description: "{cm:LaunchProgram,VORQALUX}"; Flags: nowait postinstall skipifsilent

[Code]
// Désinstallation. Données de l'application sous {localappdata}\VORQALUX (apps/desktop/src/consent.rs
// et recv.rs) : GARDÉES par défaut. Mode graphique : une question, réponse « Non » par défaut.
// Mode silencieux : rien n'est supprimé, sauf avec /SUPPRIMERDONNEES=1. « Oui » ou ce paramètre
// suppriment exactement : l'accord à l'avertissement de scintillement, le bilan de la dernière
// réception, le magasin des réceptions interrompues, puis les dossiers reception et VORQALUX
// s'ils sont vides. Les fichiers REÇUS (par défaut Téléchargements\VORQALUX, ou le dossier choisi
// dans l'application) ne sont jamais touchés.
var
  SupprimerDonnees: Boolean;

// /SUPPRIMERDONNEES=1 sur la ligne de commande (transmise à la seconde phase du programme de
// désinstallation).
function ParametreSuppression: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/SUPPRIMERDONNEES=1') = 0 then
      Result := True;
end;

procedure SupprimerFichier(const Nom: String);
begin
  if FileExists(Nom) then
    if DeleteFile(Nom) then
      Log('Données supprimées : ' + Nom)
    else
      Log('Suppression impossible : ' + Nom);
end;

procedure SupprimerDonneesUtilisateur;
var
  D: String;
begin
  D := ExpandConstant('{localappdata}\VORQALUX');
  SupprimerFichier(D + '\accord-scintillement.txt');
  SupprimerFichier(D + '\reception\bilan-derniere-reception.json');
  if DirExists(D + '\reception\magasin') then
    if DelTree(D + '\reception\magasin', True, True, True) then
      Log('Données supprimées : ' + D + '\reception\magasin')
    else
      Log('Suppression impossible : ' + D + '\reception\magasin');
  RemoveDir(D + '\reception');
  RemoveDir(D);
end;

// vorqalux.exe encore verrouillé un court instant après la suppression des fichiers (vu une fois
// sur quatre essais, cause non établie) : nouvelles tentatives toutes les 500 ms pendant 5 s au
// plus, puis le dossier d'installation est retiré s'il est vide. L'application ne pose pas de
// mutex (AppMutex impossible) et le gestionnaire de redémarrage n'agit qu'à l'installation.
procedure RetenterExecutable;
var
  Exe: String;
  I: Integer;
begin
  Exe := ExpandConstant('{app}\vorqalux.exe');
  I := 0;
  while FileExists(Exe) and (I < 10) do begin
    Sleep(500);
    I := I + 1;
    if DeleteFile(Exe) then
      Log('vorqalux.exe supprimé à la nouvelle tentative ' + IntToStr(I));
  end;
  if FileExists(Exe) then
    Log('vorqalux.exe toujours présent après 5 s : ' + Exe);
  RemoveDir(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  case CurUninstallStep of
    usUninstall:
      begin
        if ParametreSuppression then
          SupprimerDonnees := True
        else if UninstallSilent then
          SupprimerDonnees := False
        else
          SupprimerDonnees := MsgBox(CustomMessage('DeleteDataQuestion'), mbConfirmation,
            MB_YESNO or MB_DEFBUTTON2) = IDYES;
        if SupprimerDonnees then
          Log('Données de l''application : à supprimer')
        else
          Log('Données de l''application : gardées');
      end;
    usPostUninstall:
      begin
        RetenterExecutable;
        if SupprimerDonnees then
          SupprimerDonneesUtilisateur;
      end;
  end;
end;
