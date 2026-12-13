<#
.SYNOPSIS
Joue en une fois tout ce de la recette qu'une machine peut jouer sur le zip d'une version, et rend un seul tableau.

.DESCRIPTION
L'appli est lancée depuis le zip, dans un profil jetable sous .work\recette\<version> : installation refusée puis
acceptée, assistant, réglage, recherche de mise à jour (avec et sans réseau), budgets, petite fenêtre, copie d'un modèle,
mise à jour depuis la version d'avant, désinstallation et raccourci. La fenêtre de l'appli et les fenêtres de Windows
s'ouvrent et se ferment plusieurs fois : compte une dizaine de minutes, sans toucher à la souris.

L'installation réelle, le vrai Bureau et les modèles ne sont pas touchés. Rien n'est téléchargé : le jeu de test (courbe
de qualité) et les gestes à la souris ou au clavier restent à part, et le tableau le dit.

    .\tools\recette.ps1                  joue la recette de la version du dépôt
    .\tools\recette.ps1 -Montrer         essai à blanc : dit ce qui serait joué, sans rien ouvrir
    .\tools\recette.ps1 -Version 0.3.0   une autre version
    .\tools\recette.ps1 -Garder          garde le profil jetable pour l'inspecter
    .\tools\recette.ps1 -Seulement Ressortir   rejoue l'installation puis ce seul parcours
#>
[CmdletBinding()]
param(
    # La version à essayer. Par défaut : celle du dépôt.
    # Elle nomme le dossier d'essai, effacé à chaque lancement : rien d'autre qu'un numéro, sinon il sortirait de .work.
    [ValidatePattern('^\d+\.\d+\.\d+(-essai\.[1-9]\d*)?$')]
    [string]$Version,
    # Le zip de cette version. Par défaut : celui de .work\publier\v<version>.
    [string]$Zip,
    # Le zip de la version d'avant, pour l'essai de mise à jour. Par défaut : le plus récent des autres dossiers.
    [string]$ZipPrecedent,
    # Dit ce qui serait joué, sans rien ouvrir ni écrire.
    [switch]$Montrer,
    # Garde le profil jetable après l'essai.
    [switch]$Garder,
    # Début du nom d'un parcours : seuls l'installation et lui sont rejoués, dans un dossier à part.
    [ValidateSet('Réglages', 'Budgets', 'Petite', 'Ressortir', 'Raccourci', 'Mise')]
    [string]$Seulement
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$racine = Split-Path -Parent $PSScriptRoot
if (-not $Version) { $Version = & (Join-Path $PSScriptRoot 'version.ps1') }
$publier = Join-Path $racine '.work\publier'
if (-not $Zip) { $Zip = Join-Path $publier "v$Version\Aria-Etabli-$Version.zip" }
if (-not $ZipPrecedent) {
    $avant = Get-ChildItem -LiteralPath $publier -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^v(\d+\.\d+\.\d+)$' -and [version]$_.Name.Substring(1) -lt [version]($Version -replace '-.*$') } |
        Sort-Object { [version]$_.Name.Substring(1) } | Select-Object -Last 1
    if ($avant) { $ZipPrecedent = Join-Path $avant.FullName "Aria-Etabli-$($avant.Name.Substring(1)).zip" }
}
$travail = Join-Path $racine ".work\recette\$Version$(if ($Seulement) { "-$Seulement" })"
$profil = Join-Path $travail 'profil'
$donnees = Join-Path $profil '.Aria-Etabli'
$installe = Join-Path $donnees 'programme\Aria-Etabli.exe'
$journal = Join-Path $donnees 'journal.json'

$parcours = @(
    'Installation : refusée, puis acceptée, relance depuis programme\'
    'Assistant : premier lancement jusqu''au bout, puis rouvert depuis les Paramètres'
    'Réglage changé : noté au journal avec l''ancienne et la nouvelle valeur'
    'Mise à jour : « Vérifier maintenant », avec le réseau puis avec un faux proxy'
    'Budgets : trois ouvertures, mémoire au repos (2 min), processeur fenêtre réduite'
    'Petite fenêtre : Accueil, Journal, Paramètres à 900 × 600 (captures à regarder)'
    'Ressortir un modèle : copie d''un petit modèle synthétique, un seul octet changé, rien d''écrasé'
    'Mise à jour à la main depuis la version d''avant : réglages gardés, ancienne version rangée'
    'Raccourci et désinstallation : avec et sans les données, raccourci étranger laissé tel quel'
)
$aToi = @(
    'lancer l''exe depuis l''aperçu du zip dans l''Explorateur : il doit demander de décompresser'
    'glisser la fenêtre par la bande du haut, double-cliquer pour agrandir'
    'déposer les fichiers d''un modèle sur la page « Inspecter »'
    'parcourir l''appli au clavier : le focus se voit partout'
    'couper les animations de Windows : le fond devient une image fixe'
)

if ($Montrer) {
    Write-Host "Recette de la version $Version, en un seul lancement (une dizaine de minutes) :"
    $parcours | ForEach-Object { Write-Host "  - $_" }
    Write-Host "Zip essayé    : $Zip $(if (-not (Test-Path -LiteralPath $Zip)) { '(absent)' })"
    Write-Host "Version d'avant : $(if ($ZipPrecedent) { $ZipPrecedent } else { 'aucune : la mise à jour ne sera pas jouée' })"
    Write-Host "Profil jetable  : $profil"
    Write-Host 'Restera à toi :'
    $aToi | ForEach-Object { Write-Host "  - $_" }
    return
}

if (-not (Test-Path -LiteralPath $Zip)) { throw "Zip introuvable : $Zip. Publie la version, ou donne -Zip." }
if (Get-Process -Name Aria-Etabli -ErrorAction SilentlyContinue) {
    throw 'Aria Etabli est ouverte : ferme-la (une seule instance à la fois), puis relance.'
}

Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Recette {
    public delegate bool Rappel(IntPtr h, IntPtr p);
    [StructLayout(LayoutKind.Sequential)] public struct Cadre { public int Gauche, Haut, Droite, Bas; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Cadre r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Rappel r, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    public static List<IntPtr> Enfants(IntPtr parent, string classe) {
        List<IntPtr> liste = new List<IntPtr>();
        EnumChildWindows(parent, delegate(IntPtr h, IntPtr p) {
            StringBuilder s = new StringBuilder(256); GetClassName(h, s, 256);
            if (s.ToString() == classe) { liste.Add(h); }
            return true;
        }, IntPtr.Zero);
        return liste;
    }
}
'@
[Recette]::SetProcessDPIAware() | Out-Null

$auto = [Windows.Automation.AutomationElement]
$resultats = New-Object Collections.Generic.List[object]
$script:appli = $null
$script:arret = $false
$plantages = New-Object Collections.Generic.HashSet[string]

# --- Piloter l'appli -------------------------------------------------------------------------------------------------

function Lister-Element([string]$type) {
    if (-not $script:appli) { return @() }
    $script:appli.Refresh()
    if ($script:appli.HasExited -or $script:appli.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
    $condition = [Windows.Automation.Condition]::TrueCondition
    if ($type) {
        $condition = New-Object Windows.Automation.PropertyCondition($auto::ControlTypeProperty, [Windows.Automation.ControlType]::$type)
    }
    @($auto::FromHandle($script:appli.MainWindowHandle).FindAll('Descendants', $condition))
}

function Lire-Page { (Lister-Element 'Text' | ForEach-Object { $_.Current.Name }) -join ' ¦ ' }
function Lire-Bouton { (Lister-Element 'Button' | ForEach-Object { $_.Current.Name.Trim() } | Where-Object { $_ }) -join ' / ' }

function Attendre([scriptblock]$Condition, [int]$Secondes = 20) {
    $limite = (Get-Date).AddSeconds($Secondes)
    do {
        if (& $Condition) { return $true }
        Start-Sleep -Milliseconds 300
    } while ((Get-Date) -lt $limite)
    return $false
}

function Trouver([string]$texte, [string]$type) {
    Lister-Element $type | Where-Object { $_.Current.Name -and $_.Current.Name.Trim() -ilike $texte } | Select-Object -First 1
}

# Clique le premier élément cliquable de ce nom (le dernier avec -Dernier : le bouton d'une boîte de dialogue).
function Cliquer([string]$texte, [switch]$Dernier) {
    $script:cible = $null
    $trouve = Attendre {
        $liste = @(Lister-Element '' | Where-Object {
                $_.Current.Name -and $_.Current.Name.Trim() -ieq $texte -and
                ($_.GetSupportedPatterns() | Where-Object ProgrammaticName -Match 'Invoke|SelectionItem') })
        if ($liste.Count) { $script:cible = if ($Dernier) { $liste[-1] } else { $liste[0] } }
        $null -ne $script:cible
    } 10
    if (-not $trouve) { return $false }
    if ($script:cible.GetSupportedPatterns() | Where-Object ProgrammaticName -Like '*Invoke*') {
        $script:cible.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    }
    else { $script:cible.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select() }
    Start-Sleep -Milliseconds 800
    return $true
}

function Cocher([string]$motif) {
    $case = Trouver $motif 'CheckBox'
    if (-not $case) { throw "case « $motif » introuvable" }
    $case.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 800
}

# La fenêtre « Ouvrir » ou « Choisir un dossier » de Windows : écrit le chemin, puis valide.
function Designer([string]$chemin) {
    $script:dialogue = $null
    $ok = Attendre {
        $parProcessus = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $script:appli.Id)
        $classe = New-Object Windows.Automation.PropertyCondition($auto::ClassNameProperty, '#32770')
        foreach ($f in $auto::RootElement.FindAll('Children', $parProcessus)) {
            $script:dialogue = if ($f.Current.ClassName -eq '#32770') { $f } else { $f.FindFirst('Descendants', $classe) }
            if ($script:dialogue) { break }
        }
        $null -ne $script:dialogue
    }
    if (-not $ok) { throw 'la fenêtre de Windows n''est pas apparue' }
    Start-Sleep -Milliseconds 700
    $poignee = [IntPtr]$script:dialogue.Current.NativeWindowHandle
    $listes = [Recette]::Enfants($poignee, 'ComboBoxEx32')
    # @() : un « if » déballe la liste, et un seul champ n'aurait plus de Count.
    $saisies = @(if ($listes.Count) { [Recette]::Enfants($listes[0], 'Edit') } else { [Recette]::Enfants($poignee, 'Edit') })
    if (-not $saisies.Count) { throw 'champ de saisie introuvable dans la fenêtre de Windows' }
    [Recette]::SendMessage($saisies[0], 0x000C, [IntPtr]::Zero, $chemin) | Out-Null
    [Recette]::PostMessage([Recette]::GetDlgItem($poignee, 1), 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    Start-Sleep -Seconds 2
}

function Lister-Appli {
    @(Get-Process -Name Aria-Etabli -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($travail, 'OrdinalIgnoreCase') })
}

function Attendre-Fenetre {
    $pret = Attendre {
        $script:appli.Refresh()
        -not $script:appli.HasExited -and $script:appli.MainWindowHandle -ne [IntPtr]::Zero -and
        @(Lister-Element 'Button').Count -ge 2  # la fenêtre d'installation n'en a que deux
    } 30
    if (-not $pret) {
        $etat = if ($script:appli.HasExited) { 'l''appli s''est fermée' }
        elseif ($script:appli.MainWindowHandle -eq [IntPtr]::Zero) { 'aucune fenêtre' }
        else { "boutons vus : $(Lire-Bouton)" }
        $autres = @(Lister-Appli | Where-Object Id -NE $script:appli.Id).Count
        if ($autres) { $etat += ", $autres autre(s) copie(s) d'essai ouverte(s)" }
        throw "la fenêtre de l'appli n'est pas apparue ($etat)"
    }
}

# Une copie d'essai restée ouverte ferait quitter aussitôt la suivante : une seule instance à la fois.
function Arreter-Appli {
    Lister-Appli | Stop-Process -Force -ErrorAction SilentlyContinue
    $null = Attendre { @(Lister-Appli).Count -eq 0 } 10
    $script:appli = $null
}

function Ouvrir-Appli([string]$exe = $installe) {
    $script:appli = Start-Process -FilePath $exe -PassThru
    Attendre-Fenetre
}

function Fermer-Appli {
    if (-not (Test-Path -LiteralPath $installe)) { return }
    if ($script:appli -and -not $script:appli.HasExited) {
        Start-Process -FilePath $installe -ArgumentList '--quitter' -Wait
        $null = $script:appli.WaitForExit(20000)
    }
    Start-Sleep -Seconds 1
}

# Depuis l'exe d'un zip décompressé : coche éventuellement le raccourci, clique « Installer », retrouve l'appli relancée.
function Installer-Zip([string]$exe, [switch]$Raccourci) {
    Ouvrir-Appli $exe
    if ($Raccourci) { Cocher '*raccourci*' }
    $premier = $script:appli
    if (-not (Cliquer 'Installer')) { throw 'bouton « Installer » introuvable' }
    $null = $premier.WaitForExit(30000)
    if (-not (Attendre { @(Lister-Appli | Where-Object Path -EQ $installe).Count -gt 0 } 30)) { throw 'l''appli ne s''est pas relancée' }
    $script:appli = @(Lister-Appli | Where-Object Path -EQ $installe)[0]
    Attendre-Fenetre
}

function Finir-Assistant {
    $ecrans = 0
    $null = Attendre { (Lire-Bouton) -match '(?i)(Suivant|Terminer|Commencer)' } 8
    while ($ecrans -lt 10) {
        $boutons = Lire-Bouton
        $suite = @('Suivant', 'Terminer', 'Commencer') | Where-Object { $boutons -match "(?i)(^| / )$_( / |$)" } | Select-Object -First 1
        if (-not $suite) { break }
        $null = Cliquer $suite
        $ecrans++
    }
    return $ecrans
}

# Sans taille, la fenêtre est prise telle qu'elle est.
function Capturer([string]$nom, [int]$largeur, [int]$hauteur) {
    if ($largeur) {
        $echelle = [Recette]::GetDpiForWindow($script:appli.MainWindowHandle) / 96
        [Recette]::SetWindowPos($script:appli.MainWindowHandle, [IntPtr]::Zero, 40, 0, [int]($largeur * $echelle), [int]($hauteur * $echelle), 0x0004) | Out-Null
        Start-Sleep -Seconds 1
    }
    $r = New-Object Recette+Cadre
    [Recette]::GetWindowRect($script:appli.MainWindowHandle, [ref]$r) | Out-Null
    $image = New-Object Drawing.Bitmap(($r.Droite - $r.Gauche), ($r.Bas - $r.Haut))
    $dessin = [Drawing.Graphics]::FromImage($image)
    $contexte = $dessin.GetHdc()
    [Recette]::PrintWindow($script:appli.MainWindowHandle, $contexte, 2) | Out-Null
    $dessin.ReleaseHdc($contexte)
    $dessin.Dispose()
    $image.Save((Join-Path $travail "$nom.png"))
    $image.Dispose()
}

# La fenêtre au moment d'un raté, s'il en reste une : sans elle, la cause se devine. Rend la mention à joindre à la preuve.
function Capturer-Rate([string]$quoi) {
    $nom = "rate-$($quoi -replace '\W+', '-')"
    try {
        if (-not $script:appli) { return '' }
        $script:appli.Refresh()
        if ($script:appli.HasExited -or $script:appli.MainWindowHandle -eq [IntPtr]::Zero) { return '' }
        Capturer $nom
        return " ; capture : $nom.png"
    }
    catch { return '' }  # la capture ne doit pas cacher le raté
}

function Lire-Journal {
    if (-not (Test-Path -LiteralPath $journal)) { return @() }
    $lignes = [IO.File]::ReadAllText($journal, [Text.Encoding]::UTF8) | ConvertFrom-Json
    @($lignes | ForEach-Object { "$($_.type) : $($_.bilan)" })
}

function Lire-Arbre([int]$pere) {
    $tous = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = @($pere)
    do {
        $nouveaux = @($tous | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids } | ForEach-Object { $_.ProcessId })
        $ids += $nouveaux
    } while ($nouveaux.Count -gt 0)
    $ids
}

function Lire-Lien([string]$dossier) {
    $coquille = New-Object -ComObject WScript.Shell
    (Get-ChildItem -LiteralPath $dossier -Filter '*Etabli*.lnk' -ErrorAction SilentlyContinue |
        ForEach-Object { "$($_.Name) -> $($coquille.CreateShortcut($_.FullName).TargetPath)" }) -join ' | '
}

function Noter([string]$quoi, [bool]$reussi, [string]$preuve) {
    $resultats.Add([pscustomobject]@{ Essai = $quoi; Verdict = $(if ($reussi) { 'ok' } else { 'RATÉ' }); Preuve = $preuve })
    Write-Host "  $(if ($reussi) { 'ok  ' } else { 'RATÉ' }) $quoi"
}

# La désinstallation avec les données efface le journal : les plantages se relèvent au fil de l'eau.
function Relever-Plantage {
    foreach ($ligne in @(Lire-Journal | Where-Object { $_ -match 'plantage' })) { $null = $plantages.Add($ligne) }
}

# Un parcours qui casse est noté, l'appli d'essai fermée, et la recette continue.
function Jouer([string]$quoi, [scriptblock]$essai) {
    if ($script:arret) { return }
    if ($Seulement -and $quoi -ne 'Installation' -and $quoi -notlike "$Seulement*") { return }
    try { & $essai }
    catch {
        $message = $_.Exception.Message
        Noter $quoi $false "$message$(Capturer-Rate $quoi)"
    }
    finally {
        Arreter-Appli
        Start-Sleep -Seconds 1
        Relever-Plantage
    }
}

# Un petit modèle à experts, et les deux séries gardées d'une courbe qui fait choisir 6 experts sur 8.
function Fabriquer-Essai {
    $flux = New-Object IO.MemoryStream
    $w = New-Object IO.BinaryWriter($flux)
    $texte = { param($s) $o = [Text.Encoding]::UTF8.GetBytes($s); $w.Write([uint64]$o.Length); $w.Write($o) }
    $w.Write([Text.Encoding]::ASCII.GetBytes('GGUF')); $w.Write([uint32]3); $w.Write([uint64]1); $w.Write([uint64]4)
    & $texte 'general.architecture'; $w.Write([uint32]8); & $texte 'zzz'
    foreach ($cle in @(@('zzz.expert_count', 16), @('zzz.expert_used_count', 8), @('zzz.block_count', 1))) {
        & $texte $cle[0]; $w.Write([uint32]4); $w.Write([uint32]$cle[1])
    }
    & $texte 'blk.0.w'; $w.Write([uint32]1); $w.Write([uint64]32); $w.Write([uint32]0); $w.Write([uint64]0)
    while ($flux.Length % 32) { $w.Write([byte]0) }
    for ($i = 0; $i -lt 128; $i++) { $w.Write([byte](($i * 7 + 3) % 251)) }
    $w.Flush()
    $octets = $flux.ToArray()
    $w.Dispose()
    $modeles = Join-Path $profil 'modeles'
    $mesures = Join-Path $donnees 'mesures'
    New-Item -ItemType Directory -Force -Path $modeles, $mesures, (Join-Path $profil 'copies') | Out-Null
    [IO.File]::WriteAllBytes((Join-Path $modeles 'synth.gguf'), $octets)

    $modele = @{ fichier = 'synth.gguf'; taille_octets = $octets.Length; parametres = 32 }
    $moteur = @{ nom = 'llama-cpp'; version = '1.1.1'; build_info = $null; carte_graphique = $null }
    $vitesses = @()
    $qualites = @()
    foreach ($point in @(@(2, 130, 0.55), @(4, 110, 0.84), @(6, 90, 0.88), @(8, 70, 0.90))) {
        $experts, $vitesse, $juste = $point
        $vitesses += @{ date = '2026-01-01T10:00:00+01:00'
            configuration = @{ modele = $modele; moteur = $moteur; reglages = @{ repetitions = 3; prompt_jetons = 512; generation_jetons = 128; experts_actifs = $experts } }
            generation = @{ moyenne = $vitesse; ecart_type = 2.0; echantillons = @(($vitesse - 1), $vitesse, ($vitesse + 1)) } }
        $qualites += @{ date = '2026-01-01T10:05:00+01:00'
            configuration = @{ modele = $modele; moteur = $moteur; questions = 50; protocole = @{ mode = 'chat' }; reglages = @{ experts_actifs = $experts } }
            strict = @{ proportion = $juste; wilson_bas = $juste - 0.1; wilson_haut = [Math]::Min(1.0, $juste + 0.1) } }
    }
    $sansBom = New-Object Text.UTF8Encoding $false
    [IO.File]::WriteAllText((Join-Path $mesures '2026-01-01T10-00-00-vitesse-synth.json'), (@{ resultats = $vitesses } | ConvertTo-Json -Depth 10), $sansBom)
    [IO.File]::WriteAllText((Join-Path $mesures '2026-01-01T10-05-00-qualite-synth.json'), (@{ resultats = $qualites } | ConvertTo-Json -Depth 10), $sansBom)
}

# --- La recette ------------------------------------------------------------------------------------------------------

if (Test-Path -LiteralPath $travail) { Remove-Item -LiteralPath $travail -Recurse -Force }
$extrait = Join-Path $travail 'zip'
New-Item -ItemType Directory -Force -Path $extrait, $profil, (Join-Path $profil 'Desktop'), (Join-Path $profil 'Documents') | Out-Null
Expand-Archive -LiteralPath $Zip -DestinationPath $extrait
$source = Join-Path $extrait "Aria-Etabli-$Version\Aria-Etabli.exe"

$vrai = $env:USERPROFILE
$proxy = $env:HTTPS_PROXY
$proxyHttp = $env:HTTP_PROXY
# Le chemin se retient maintenant : sous le faux profil, Windows peut ensuite répondre avec le Bureau d'essai.
$cheminBureau = [Environment]::GetFolderPath('Desktop')
$bureauReel = Lire-Lien $cheminBureau
$exeReel = Join-Path $vrai '.Aria-Etabli\programme\Aria-Etabli.exe'
$empreinteReelle = if (Test-Path -LiteralPath $exeReel) { (Get-FileHash -LiteralPath $exeReel).Hash } else { '' }
$debut = Get-Date
Write-Host "Recette de la version $Version : ne touche ni à la souris ni au clavier."

try {
    $env:USERPROFILE = $profil

    Jouer 'Installation' {
        Ouvrir-Appli $source
        $clique = Cliquer 'Annuler'
        $ferme = $script:appli.WaitForExit(15000)
        $absent = -not (Test-Path -LiteralPath $installe)
        $preuve = 'l''appli se ferme, programme\ absent'
        if (-not ($ferme -and $absent)) {
            $preuve = "« Annuler » $(if ($clique) { 'cliqué' } else { 'introuvable' }), " +
                "appli $(if ($ferme) { 'fermée' } else { 'encore ouverte après 15 s' }), " +
                "programme\ $(if ($absent) { 'absent' } else { 'présent' })$(Capturer-Rate 'Refus')"
        }
        Noter 'Installation refusée : rien n''est installé' ($ferme -and $absent) $preuve
        Arreter-Appli
        Installer-Zip $source
        Noter 'Installation acceptée : relance depuis programme\' ($script:appli.Path -eq $installe) $script:appli.Path
        $ecrans = Finir-Assistant
        Noter 'Assistant au premier lancement' ($ecrans -ge 1 -and (Lire-Bouton) -notmatch '(?i)(Suivant|Terminer|Passer)') "$ecrans écran(s)"
        Fermer-Appli
    }
    # Sans appli installée, chaque parcours échouerait sur « fichier introuvable » : un seul raté dit mieux la cause.
    if (-not (Test-Path -LiteralPath $installe)) {
        Noter 'Parcours suivants' $false 'non joués : l''appli ne s''est pas installée'
        $script:arret = $true
    }

    Jouer 'Réglages et mise à jour' {
        Ouvrir-Appli
        $null = Cliquer 'Paramètres'
        $null = Cliquer 'Revoir l''assistant'
        $ecrans = Finir-Assistant
        Noter 'Assistant rouvert depuis les Paramètres' ($ecrans -ge 1) "$ecrans écran(s)"
        $null = Cliquer 'Paramètres'
        Cocher 'Afficher le fond*'
        $ligne = Lire-Journal | Where-Object { $_ -like '*fond.actif*' } | Select-Object -Last 1
        Noter 'Réglage changé, noté au journal' ([bool]$ligne) "$ligne"
        Cocher 'Afficher le fond*'
        $null = Cliquer 'Vérifier maintenant'
        $ok = Attendre { (Lire-Page) -match '(?i)est à jour|nouvelle version' } 20
        Noter 'Recherche de mise à jour' $ok 'réponse de GitHub affichée dans la page'
        Fermer-Appli

        $env:HTTPS_PROXY = 'http://127.0.0.1:9'
        $env:HTTP_PROXY = 'http://127.0.0.1:9'
        Ouvrir-Appli
        $null = Cliquer 'Paramètres'
        $null = Cliquer 'Vérifier maintenant'
        $ok = Attendre { (Lire-Page) -match 'recherche impossible' } 20
        $note = [bool](Lire-Journal | Where-Object { $_ -like '*recherche impossible*' })
        Noter 'Réseau coupé : dit dans la page et au journal, sans fermer' ($ok -and $note -and -not $script:appli.HasExited) 'faux proxy'
        Fermer-Appli
        $env:HTTPS_PROXY = $proxy
        $env:HTTP_PROXY = $proxyHttp
    }
    $env:HTTPS_PROXY = $proxy
    $env:HTTP_PROXY = $proxyHttp

    Jouer 'Budgets' {
        $durees = @()
        foreach ($essai in 1, 2, 3) {
            $chrono = [Diagnostics.Stopwatch]::StartNew()
            $script:appli = Start-Process -FilePath $installe -PassThru
            $null = Attendre { $script:appli.Refresh(); $script:appli.MainWindowHandle -ne [IntPtr]::Zero -and (Trouver 'Accueil' 'Button') } 30
            $durees += $chrono.Elapsed.TotalSeconds
            if ($essai -lt 3) { Fermer-Appli }
        }
        $pire = ($durees | Measure-Object -Maximum).Maximum
        Noter 'Ouverture en 3 s au plus' ($pire -le 3) (($durees | ForEach-Object { '{0:N2} s' -f $_ }) -join ', ')
        $null = Cliquer 'Accueil'
        Start-Sleep -Seconds 120
        $ids = Lire-Arbre $script:appli.Id
        $memoire = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.IDProcess -in $ids } |
                Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
        Noter 'Mémoire au repos : 200 Mo au plus' ($memoire -le 200) ('{0:N0} Mo' -f $memoire)
        $auto::FromHandle($script:appli.MainWindowHandle).GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState([Windows.Automation.WindowVisualState]::Minimized)
        Start-Sleep -Seconds 10
        $cumul = { (Get-Process -Id (Lire-Arbre $script:appli.Id) -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
        $a = & $cumul
        Start-Sleep -Seconds 30
        $part = ((& $cumul) - $a) / 300
        Noter 'Fenêtre réduite : processeur près de zéro' ($part -lt 5) ('{0:N2} % d''un cœur' -f $part)
        Fermer-Appli
    }

    Jouer 'Petite fenêtre' {
        Ouvrir-Appli
        foreach ($page in 'Accueil', 'Journal', 'Paramètres') {
            $null = Cliquer $page
            Capturer "petite-$page" 900 600
        }
        Noter 'Petite fenêtre : captures prises (à regarder)' $true 'petite-*.png'
        Fermer-Appli
    }

    Jouer 'Ressortir un modèle' {
        Fabriquer-Essai
        $synth = Join-Path $profil 'modeles\synth.gguf'
        $copies = Join-Path $profil 'copies'
        Ouvrir-Appli
        $null = Cliquer 'Inspecter'
        $null = Cliquer 'Ouvrir un modèle'
        Designer $synth
        $null = Cliquer 'Courbe'
        $ok = Attendre { (Lire-Page) -match '6 experts au lieu de 8' }
        Noter 'Le réglage proposé vient de la courbe' $ok '6 experts au lieu de 8'
        $null = Cliquer 'Choisir le dossier'
        Designer $copies
        $null = Cliquer 'Ressortir le modèle'
        $null = Attendre { (Lire-Page) -match 'Copie écrite' } 60
        $copie = Join-Path $copies 'synth-experts-6.gguf'
        $a = [IO.File]::ReadAllBytes($synth)
        $b = [IO.File]::ReadAllBytes($copie)
        $differents = 0
        for ($i = 0; $i -lt $a.Length; $i++) { if ($a[$i] -ne $b[$i]) { $differents++ } }
        $caches = @(Get-ChildItem -LiteralPath $copies -Force -Directory).Count
        Noter 'Copie : un seul octet changé, aucun reste' ($a.Length -eq $b.Length -and $differents -eq 1 -and $caches -eq 0) "$differents octet(s) différent(s)"
        $null = Cliquer 'Choisir le dossier'
        Designer $copies
        $ok = Attendre { (Lire-Page) -match 'existe déjà' }
        Noter 'Copie : un fichier existant n''est pas remplacé' $ok 'refus « existe déjà »'
        Capturer 'ressortir' 900 1500
        Fermer-Appli
    }

    Jouer 'Raccourci et désinstallation' {
        $bureau = Join-Path $profil 'Desktop'
        $desinstaller = {
            param([bool]$avecDonnees)
            Ouvrir-Appli
            $null = Cliquer 'Paramètres'
            $null = Cliquer 'Désinstaller'
            if ($avecDonnees) { Cocher '*mes donn*' }
            $null = Cliquer 'Désinstaller' -Dernier
            Start-Sleep -Seconds 3
            if (-not (Cliquer 'Fermer l''appli')) { $null = Cliquer 'Fermer' }
            $null = $script:appli.WaitForExit(20000)
            Start-Sleep -Seconds 20
        }
        & $desinstaller $false
        Noter 'Désinstallation : programme retiré, données gardées' (-not (Test-Path -LiteralPath $installe) -and (Test-Path -LiteralPath $journal)) $donnees
        Installer-Zip $source -Raccourci
        $lien = Lire-Lien $bureau
        Noter 'Raccourci créé si la case est cochée' ($lien -like "*$installe*") $lien
        Fermer-Appli
        & $desinstaller $false
        Noter 'Désinstallation : raccourci retiré' (-not (Lire-Lien $bureau)) 'Bureau d''essai vide'
        $coquille = New-Object -ComObject WScript.Shell
        $etranger = $coquille.CreateShortcut((Join-Path $bureau 'Aria Etabli.lnk'))
        $etranger.TargetPath = "$env:SystemRoot\System32\notepad.exe"
        $etranger.Save()
        Installer-Zip $source -Raccourci
        Fermer-Appli
        Relever-Plantage
        & $desinstaller $true
        Noter 'Raccourci étranger laissé tel quel' ((Lire-Lien $bureau) -like '*notepad.exe*') (Lire-Lien $bureau)
        Noter 'Désinstallation avec les données : tout part' (-not (Test-Path -LiteralPath $donnees)) $donnees
    }

    if ($ZipPrecedent -and (Test-Path -LiteralPath $ZipPrecedent)) {
        Jouer 'Mise à jour à la main' {
            $vieux = Join-Path $travail 'zip-avant'
            Expand-Archive -LiteralPath $ZipPrecedent -DestinationPath $vieux -Force
            $avant = (Get-ChildItem -LiteralPath $vieux -Recurse -Filter Aria-Etabli.exe | Select-Object -First 1).FullName
            Installer-Zip $avant
            $null = Cliquer 'Passer'
            $null = Cliquer 'Paramètres'
            Cocher 'Afficher le fond*'
            Fermer-Appli
            Installer-Zip $source
            $null = Cliquer 'Passer'
            $reglages = [IO.File]::ReadAllText((Join-Path $donnees 'reglages.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json
            $gardees = @(Get-ChildItem -LiteralPath (Join-Path $donnees 'sauvegardes') -Recurse -Filter Aria-Etabli.exe -ErrorAction SilentlyContinue)
            Noter 'Mise à jour : réglages gardés, ancienne version rangée' (-not $reglages.fond.actif -and $gardees.Count -gt 0) "$($gardees.Count) ancienne(s) version(s)"
            Fermer-Appli
        }
    }

    Noter 'Aucun plantage au journal' ($plantages.Count -eq 0) "$($plantages.Count) ligne(s)"
}
finally {
    $env:USERPROFILE = $vrai
    $env:HTTPS_PROXY = $proxy
    $env:HTTP_PROXY = $proxyHttp
    Lister-Appli | Stop-Process -Force -ErrorAction SilentlyContinue
}

$bureauIntact = (Lire-Lien $cheminBureau) -eq $bureauReel
$empreinteApres = if (Test-Path -LiteralPath $exeReel) { (Get-FileHash -LiteralPath $exeReel).Hash } else { '' }
$exeIntact = $empreinteApres -eq $empreinteReelle
$constat = "Bureau $(if ($bureauIntact) { 'identique' } else { 'DIFFÉRENT' }), exe installé $(if ($exeIntact) { 'identique' } else { 'DIFFÉRENT' })"
Noter 'Ton installation et ton Bureau n''ont pas bougé' ($bureauIntact -and $exeIntact) $constat

# --- Le compte rendu -------------------------------------------------------------------------------------------------

$rates = @($resultats | Where-Object Verdict -NE 'ok')
$lignes = New-Object Collections.Generic.List[string]
$lignes.Add("# Recette $Version")
$lignes.Add('')
$lignes.Add("$($resultats.Count - $rates.Count) essai(s) réussi(s), $($rates.Count) raté(s), en $([int]((Get-Date) - $debut).TotalMinutes) minute(s).")
$lignes.Add('')
$lignes.Add('| Essai | Verdict | Preuve |')
$lignes.Add('| --- | --- | --- |')
foreach ($r in $resultats) { $lignes.Add("| $($r.Essai) | $($r.Verdict) | $($r.Preuve -replace '\|', '/' -replace [regex]::Escape($racine), '.') |") }
$lignes.Add('')
$lignes.Add('## Reste à toi')
$lignes.Add('')
foreach ($geste in $aToi) { $lignes.Add("- [ ] $geste") }
$lignes.Add('')
$lignes.Add('Pas joué ici : la courbe de qualité (elle demande de télécharger le jeu de test).')

# Les captures et le compte rendu restent ; le profil jetable et les zips décompressés partent.
if (-not $Garder) {
    foreach ($dossier in $profil, $extrait, (Join-Path $travail 'zip-avant')) {
        if (Test-Path -LiteralPath $dossier) { Remove-Item -LiteralPath $dossier -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
$rendu = Join-Path $travail 'compte-rendu.md'
[IO.File]::WriteAllLines($rendu, $lignes, (New-Object Text.UTF8Encoding $false))
$resultats | Format-Table -AutoSize -Wrap | Out-Host
Write-Host "Compte rendu : $rendu"
if ($rates.Count) { exit 1 }
