<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
  <img alt="Colibri. Facile à écrire. Rapide à lancer." src="assets/hero-light.svg" width="860">
</picture>

Un petit langage de programmation qui crée de petits programmes rapides pour Windows, Linux et Mac.

[**Essayer dans le navigateur**](https://sh4rk0000.github.io/colibri/) · [**Blockibri**](https://sh4rk0000.github.io/colibri/blocks/) · [**Commencer**](#commencer) · [**Guide**](GUIDE.fr.md) · [**English**](README.md)

</div>

- **Facile.** Pas de types à écrire, pas de `:`, pas de `self.`, pas de null. Tout le langage tient sur [une page](GUIDE.fr.md).
- **Rapide.** Aussi rapide que Rust sur la plupart des petits programmes, et 8 à 260 fois plus rapide que Python : [les mesures](README.md#speed). Les points, les vecteurs et les couleurs ne coûtent rien à créer : une petite chose faite de nombres, connue d'un seul endroit, ne passe jamais par la mémoire.
- **Sûr.** La plupart des erreurs sont trouvées avant de lancer le programme, et expliquées simplement : en anglais, ou en français avec `COLIBRI_LANG=fr`.
- **Tout seul.** `coli build` crée un fichier par système, d'environ 100 Ko pour un petit programme. Rien à installer de l'autre côté.

## Commencer

**Jamais programmé ? [Blockibri](https://sh4rk0000.github.io/colibri/blocks/)** : déplace des blocs, ils deviennent un vrai programme Colibri que tu vois grandir à côté. Sur ton ordinateur, `coli blocks` lance aussi les jeux et crée les programmes pour Windows, Linux et Mac.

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
| `coli watch game.coli` | pareil, et le relance à chaque fois que tu enregistres |
| `coli step game.coli` | le montre ligne par ligne, avec ses variables |
| `coli speed game.coli` | dit quelles lignes prennent le temps |
| `coli build game.coli` | crée les programmes pour Windows, Linux et Mac |
| `coli build --web game.coli` | crée une page web qui le fait marcher |
| `coli blocks` | ouvre Blockibri |
| `coli check game.coli` | cherche les erreurs sans lancer |
| `coli tidy game.coli` | range les espaces |
| `coli find jeux` | cherche un paquet |
| `coli add table` | le prend |
| `coli update` | prend le Colibri le plus récent |

`coli build --web game.coli` crée une seule page web qui fait marcher ton jeu dans tous les navigateurs récents : mets-la sur GitHub Pages ou itch.io, ou envoie juste le fichier. [Des jeux à essayer](https://sh4rk0000.github.io/colibri/games.html).

`coli find jeux` cherche des paquets, et [la page Paquets](https://sh4rk0000.github.io/colibri/packages/) les montre tous avec leurs fonctions et leur programme : dates, menus, dés, cartes en carrés, Markdown... Pour partager le tien, donne à ton projet GitHub le sujet `colibri-package`.

`coli watch` relance ton programme à chaque fois que tu enregistres, `coli step` le montre ligne par ligne avec ses variables, même en arrière, et `coli speed` dit quelle ligne est lente.

Le premier `coli run` ou `coli build` prend quelques secondes, les suivants moins d'une.

**VS Code :** télécharge [colibri-vscode.vsix](../../releases/latest/download/colibri-vscode.vsix), puis choisis **Installer à partir d'un VSIX** dans le menu `…` des extensions. Tu auras un bouton pour lancer (F5), les erreurs soulignées pendant que tu tapes, et des suggestions.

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

**Des erreurs qui aident** (ici en français, avec `COLIBRI_LANG=fr coli run game.coli` ; sinon elles sont en anglais)

```text
Erreur dans game.coli, ligne 2 : `nmae` n'existe pas

  2 | print(nmae)
    |       ^
Conseil : tu voulais dire `name` ?
```

La suite (les mesures, comment ça marche, ce qui arrive bientôt) est dans [le README en anglais](README.md). Une idée ou un bug ? [Dis-le-nous](../../issues), en français si tu veux.

[Licence MIT](LICENSE)
