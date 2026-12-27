<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
  <img alt="Colibri. Facile à écrire. Rapide à lancer." src="assets/hero-light.svg" width="860">
</picture>

Un petit langage pour les serveurs, les API, les outils réseau et les programmes de données, qui deviennent un seul petit fichier natif.<br>
Il fait aussi des fenêtres, des jeux et des pages web. Pour Linux, Windows et Mac.

[**Essayer dans le navigateur**](https://sh4rk0000.github.io/colibri/) · [**Commencer**](#commencer) · [**Un serveur**](#une-vraie-api) · [**Guide**](GUIDE.fr.md) · [**English**](README.md)

</div>

- **Facile.** Pas de types à écrire, pas de `:`, pas de `self.`, pas de null. Tout le langage tient sur [une page](GUIDE.fr.md).
- **Rapide.** Aussi rapide que Rust sur la plupart des petits programmes, et 8 à 260 fois plus rapide que Python : [les mesures](README.md#speed).
- **Sûr.** La plupart des erreurs sont trouvées avant de lancer le programme, et expliquées simplement, en français si tu veux.
- **Tout seul.** `coli build` crée un fichier par système, d'environ 100 Ko pour un petit programme. Rien à installer de l'autre côté.

## Commencer

**Mac et Linux**, dans un terminal :

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

**Windows**, dans PowerShell :

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Ouvre ensuite un nouveau terminal : `coli new hello` crée un premier programme.

**En français :** Colibri parle anglais au départ. Mets `COLIBRI_LANG=fr` devant une commande, choisis Français dans le menu d'une page, ou dans le réglage `colibri.language` de VS Code.

## Une vraie API

Celle-ci garde des notes. Écris-la dans `app.coli`, ou prends [`examples/api.coli`](examples/api.coli) :

```python
import json
import store
import web

thing Note
    id = 0
    text = ""

notes = store.open("notes.db")
site = web.serve(8000)
print("Listening on {site.address}")

repeat
    page = site.next()
    try
        if page.path == "/notes" and page.method == "POST"
            id = len(notes.names()) + 1
            note = Note(id, json.read(page.body).text("text"))
            notes.set("/notes/{id}", note)
            page.json(note, 201)
        elif page.path == "/notes" and page.method == "GET"
            page.json([notes.get(name, Note()) for name in notes.names()])
        elif notes.has(page.path) and page.method == "GET"
            page.json(notes.get(page.path, Note()))
        else
            page.json({"error": "there is no {page.method} {page.path}"}, 404)
    catch error                          # what the visitor sent is not right
        page.json({"error": error}, 400)
```

`coli watch app.coli` la lance, et la relance à chaque fois que tu enregistres. Demande-lui ensuite quelque chose :

```console
$ curl localhost:8000/notes -d '{"text": "Buy milk"}'
{"id": 1, "text": "Buy milk"}
$ curl localhost:8000/notes
[{"id": 1, "text": "Buy milk"}]
$ curl localhost:8000/notes/1
{"id": 1, "text": "Buy milk"}
$ curl localhost:8000/notes/2
{"error": "there is no GET /notes/2"}
```

Une demande cassée reçoit une réponse 400 qui dit pourquoi, et les notes sont encore là après un redémarrage, ou un plantage.

### La mettre sur un serveur

Crée le programme pour Linux sur ton ordinateur, et copie ce seul fichier. Le serveur n'a besoin de rien d'autre : ni Colibri, ni bibliothèques.

```sh
coli build --linux app.coli
scp app-linux toi@example.com:
```

(`app-linux-arm` est pour les serveurs avec un processeur ARM.) Sur le serveur, mets-le à sa place avec `sudo install app-linux /usr/local/bin/app`, et écris ceci dans `/etc/systemd/system/app.service` :

```ini
[Unit]
Description=My API
After=network.target

[Service]
ExecStart=/usr/local/bin/app
DynamicUser=yes
StateDirectory=app
WorkingDirectory=/var/lib/app
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

`sudo systemctl enable --now app` le lance, maintenant et à chaque démarrage du serveur. Il a son propre utilisateur, pas root, et ses fichiers sont dans `/var/lib/app`.

`web.serve(8000)` ne répond qu'à son propre ordinateur. Pour l'ouvrir au monde avec un nom et https, le plus simple est de mettre [Caddy](https://caddyserver.com) devant, ou d'utiliser `web.serve_https` : [le guide](GUIDE.fr.md#https) montre les deux.

### Ce qu'un serveur n'a pas encore

- Pas de base de données SQL : `store` garde des valeurs dans un fichier, pour un seul programme à la fois.
- Pas de websockets. Pas de HTTP/2 non plus, mais un serveur comme Caddy placé devant peut le parler à sa place.
- Une demande après l'autre : beaucoup de visiteurs peuvent être connectés en même temps, mais une page qui calcule longtemps fait attendre les autres.
- Rien pour protéger des mots de passe ou signer des sessions, donc pas encore de comptes. Et `random` n'est pas fait pour des secrets.

C'est bien pour de petits services, les outils d'une équipe et des prototypes. Pour quelque chose de grand, ou avant qu'il s'occupe d'argent, de santé ou des données de beaucoup de gens, fais-le regarder par un expert.

**Tout est déjà là :** `web.serve` et `web.serve_https`, les fichiers envoyés par les visiteurs, `web.get` pour demander aux autres sites, `json`, `store`, `net` (TCP et UDP), et `parallel` pour tous les cœurs. [Le guide](GUIDE.fr.md) montre chacun, et [les exemples](examples) aussi. [La page Paquets](https://sh4rk0000.github.io/colibri/packages/) a le reste : tableurs, dates, Markdown, graphiques, menus... Pour partager le tien, donne à ton projet GitHub le sujet `colibri-package`.

## Commandes

| Commande | Ce qu'elle fait |
|:--|:--|
| `coli new app` | crée un dossier avec un premier programme |
| `coli run app.coli` | lance le programme |
| `coli watch app.coli` | lance le programme, et le relance à chaque fois que tu enregistres |
| `coli step app.coli` | le montre ligne par ligne avec ses variables, même en arrière |
| `coli speed app.coli` | dit quelles lignes prennent le temps |
| `coli build app.coli` | crée les programmes pour Windows, Linux et Mac |
| `coli build --web app.coli` | crée une seule page web qui le fait marcher |
| `coli blocks` | ouvre Blockibri dans ton navigateur |
| `coli check app.coli` | cherche les erreurs sans lancer |
| `coli tidy app.coli` | range les espaces |
| `coli find csv` | cherche un paquet |
| `coli add table` | prend un paquet |
| `coli update` | prend le Colibri le plus récent |

Le premier `coli run` ou `coli build` prend quelques secondes, les suivants moins d'une.

**VS Code :** télécharge [colibri-vscode.vsix](../../releases/latest/download/colibri-vscode.vsix), puis choisis **Installer à partir d'un VSIX** dans le menu `…` des extensions. Tu auras un bouton pour lancer (F5), les erreurs soulignées pendant que tu tapes, des suggestions, et le pas à pas.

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

**Des erreurs qui aident** (ici avec `COLIBRI_LANG=fr coli run app.coli`)

```text
Erreur dans app.coli, ligne 2 : `nmae` n'existe pas

  2 | print(nmae)
    |       ^
Conseil : tu voulais dire `name` ?
```

## Et aussi : des fenêtres, des jeux et des blocs

- **`ui`** fait des fenêtres avec des boutons, des champs et des listes en quelques lignes, comme [la calculatrice](examples/calculator.coli).
- **`game`** a des images, de la musique, les manettes et le plein écran, et `game.triangles` pour la 3D. [Joue à Nectar](https://sh4rk0000.github.io/colibri/play/nectar.html), ou lis [un jeu plus petit](examples/flappy.coli). Sur Mac et dans une page web, la carte graphique dessine ; sur Windows et Linux, ce sont tous les cœurs du processeur.
- **`coli build --web`** fait une seule page web d'un programme. Elle marche dans tous les navigateurs récents, sur les téléphones aussi : mets-la sur GitHub Pages ou itch.io, ou envoie juste le fichier. [À essayer](https://sh4rk0000.github.io/colibri/games.html).

**Jamais programmé ?** [Blockibri](https://sh4rk0000.github.io/colibri/blocks/) est un petit studio : les blocs d'un côté, ton jeu qui tourne de l'autre, et le vrai programme Colibri en dessous. Il marche dans ton navigateur, sans rien installer. Sur ton ordinateur, `coli blocks` l'ouvre pour les programmes d'un dossier.

<p align="center"><a href="https://sh4rk0000.github.io/colibri/blocks/"><img src="assets/blockibri.png" width="860" alt="Blockibri : des blocs de couleur au milieu, un jeu qui tourne en haut à droite, et son programme en Colibri en dessous"></a></p>

La suite (les mesures, comment ça marche, ce qui arrive bientôt) est dans [le README en anglais](README.md). Une idée ou un bug ? [Dis-le-nous](../../issues), en français si tu veux.

[Licence MIT](LICENSE)
