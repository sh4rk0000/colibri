<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
  <img alt="Colibri. Facile à écrire. Rapide à lancer." src="assets/hero-light.svg" width="860">
</picture>

Un petit langage de programmation qui crée de petits programmes rapides pour Windows, Linux et Mac.

[**Essayer dans le navigateur**](https://sh4rk0000.github.io/colibri/) · [**Blockibri**](https://sh4rk0000.github.io/colibri/blocks/) · [**Commencer**](#commencer) · [**Guide**](GUIDE.fr.md) · [**English**](README.md)

</div>

- **Facile.** Pas de types à écrire, pas de `:`, pas de `self.`, pas de null. Tout le langage tient sur [une page](GUIDE.fr.md).
- **Rapide.** Aussi rapide que Rust sur la plupart des petits programmes, et 8 à 260 fois plus rapide que Python : [les mesures](README.md#speed).
- **Sûr.** La plupart des erreurs sont trouvées avant de lancer le programme, et expliquées simplement, en français si tu veux.
- **Tout seul.** `coli build` crée un fichier par système, d'environ 100 Ko pour un petit programme. Rien à installer de l'autre côté.

## Commencer

**Jamais programmé ? [Blockibri](https://sh4rk0000.github.io/colibri/blocks/)** : déplace des blocs, ils deviennent un vrai programme Colibri que tu vois grandir à côté. Ça marche dans ton navigateur, sans rien installer. Sur ton ordinateur, `coli blocks` l'ouvre pour les programmes d'un dossier, et les crée aussi pour Windows, Linux et Mac.

**Mac et Linux**, dans un terminal :

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

**Windows**, dans PowerShell :

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Ouvre ensuite un nouveau terminal, et crée ton premier programme :

```sh
coli new hello
```

| Commande | Ce qu'elle fait |
|:--|:--|
| `coli new hello` | crée un dossier avec un premier programme |
| `coli run game.coli` | lance le programme |
| `coli watch game.coli` | lance le programme, et le relance à chaque fois que tu enregistres |
| `coli step game.coli` | le montre ligne par ligne avec ses variables, même en arrière |
| `coli speed game.coli` | dit quelles lignes prennent le temps |
| `coli build game.coli` | crée les programmes pour Windows, Linux et Mac |
| `coli build --web game.coli` | crée une seule page web qui le fait marcher |
| `coli blocks` | ouvre Blockibri dans ton navigateur |
| `coli check game.coli` | cherche les erreurs sans lancer |
| `coli tidy game.coli` | range les espaces |
| `coli find jeux` | cherche un paquet |
| `coli add table` | prend un paquet |
| `coli update` | prend le Colibri le plus récent |

La page de `coli build --web` marche dans tous les navigateurs récents, sur les téléphones aussi : mets-la sur GitHub Pages ou itch.io, ou envoie juste le fichier. [Des jeux à essayer](https://sh4rk0000.github.io/colibri/games.html).

[La page Paquets](https://sh4rk0000.github.io/colibri/packages/) montre tous les paquets, avec leurs fonctions et leur programme : dates, menus, dés, cartes en carrés, Markdown... Pour partager le tien, donne à ton projet GitHub le sujet `colibri-package`.

Le premier `coli run` ou `coli build` prend quelques secondes, les suivants moins d'une.

**VS Code :** télécharge [colibri-vscode.vsix](../../releases/latest/download/colibri-vscode.vsix), puis choisis **Installer à partir d'un VSIX** dans le menu `…` des extensions. Tu auras un bouton pour lancer (F5), les erreurs soulignées pendant que tu tapes, des suggestions, et le pas à pas.

**En français :** Colibri parle anglais au départ. Mets `COLIBRI_LANG=fr` devant une commande, choisis Français dans le menu d'une page, ou dans le réglage `colibri.language` de VS Code.

## Une minute de Colibri

```python coli
name = "Ada"
print("Salut {name}, 2 + 2 = {2 + 2}")

for i in 1 to 3                      # 1, 2 et 3
    print(i)

fruits = ["kiwi", "pomme"]           # les listes
fruits.add("banane")
fruits.sort()
print(fruits, fruits[0], fruits[-1])

ages = {"bob": 12, "zoe": 30}        # les dictionnaires
for who, age in ages
    if age >= 18
        print("{who} est adulte")

func double(x)                       # marche avec des nombres, des textes, des listes...
    return x * 2
print(double(21), double("ha"))

try
    print(100 / number("zéro"))
catch error                          # rien ne plante
    print(color("Oups : {error}", "red"))
```

Et tout est déjà là : Internet, sites web, JSON, réseau, fichiers, fenêtres, boutons et jeux, même [en 3D](examples/nectar/nectar.coli). Regarde [le guide](GUIDE.fr.md) et [les exemples](examples).

**Des erreurs qui aident** (ici avec `COLIBRI_LANG=fr coli run game.coli`)

```text
Erreur dans game.coli, ligne 2 : `nmae` n'existe pas

  2 | print(nmae)
    |       ^
Conseil : tu voulais dire `name` ?
```

La suite (les mesures, comment ça marche, ce qui arrive bientôt) est dans [le README en anglais](README.md). Une idée ou un bug ? [Dis-le-nous](../../issues), en français si tu veux.

[Licence MIT](LICENSE)
