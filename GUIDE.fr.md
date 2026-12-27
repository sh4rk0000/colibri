# Le guide de Colibri

Colibri est d'abord fait pour les serveurs et les API, les outils réseau et les programmes qui travaillent sur des données. Il fait aussi des fenêtres et des jeux. Tout le langage tient sur cette page : apprends-le dans l'ordre, jusqu'à la partie sur les programmes en plusieurs fichiers, puis va à ce qui t'intéresse. Pour un serveur, c'est [Ton propre site web ou ton API](#ton-propre-site-web-ou-ton-api).

Un programme est un fichier texte qui finit par `.coli`. Pour le lancer : `coli run fichier.coli`.

*[In English](GUIDE.md)*

## Installer Colibri

Sur Mac et Linux, dans un terminal :

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

Sur Windows, dans PowerShell :

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Ouvre ensuite un nouveau terminal. `coli new` crée un dossier avec un petit programme pour commencer :

```sh
coli new hello
cd hello
coli run hello.coli
```

Tout est dans le dossier `.colibri` de ton dossier personnel, et l'installeur ajoute `coli` à ton `PATH`. `coli update` prend la version la plus récente, `coli uninstall` enlève tout. Sur Windows, ces deux commandes montrent la ligne à copier dans PowerShell.

## Commencer avec des blocs : Blockibri

Jamais programmé ? Déplace des blocs : ils deviennent un vrai programme Colibri, que tu vois grandir à côté. [Ouvre Blockibri](https://sh4rk0000.github.io/colibri/blocks/), il n'y a rien à installer : les jeux y marchent aussi, dans un navigateur récent. Sur ton ordinateur, il ouvre et enregistre tes fichiers, et fabrique des programmes pour tes amis :

```sh
coli blocks              # les programmes de ce dossier, dans ton navigateur
coli blocks jeu.coli     # celui-là
```

- La page commence en anglais : choisis « Français » dans le menu en haut, et elle s'en souvient. Ou lance `COLIBRI_LANG=fr coli blocks`.
- Glisse un bloc depuis la gauche, ou touche-le. Une ligne va sous une autre, une valeur aux bouts ronds va dans un bloc, et une valeur aux bouts pointus veut dire oui ou non.
- Clique sur un nombre, un texte ou un nom pour le changer. Dans un texte, `{nom}` devient la valeur de `nom`.
- Quand quelque chose ne va pas, le message est à côté de son bloc.
- Les blocs et le texte sont le même programme : change celui que tu préfères, l'autre suit. Tous les programmes Colibri peuvent s'ouvrir, et rien ne se perd, même les commentaires : seuls les espaces du texte sont rangés.
- Avec Maj, un bloc emmène ceux d'en dessous. Pose-le à gauche pour le jeter. Tout peut s'annuler.
- Tout peut se faire au clavier : les flèches pour bouger, Entrée pour changer, `/` pour trouver un bloc. Le menu `…` montre les autres touches, et a aussi des couleurs claires.
- Les lignes entre les panneaux se déplacent, et ton navigateur s'en souvient. « Pas à pas » lance ton programme lentement, un bloc à la fois, et montre ses variables.

Sur le web, tes projets restent dans ton navigateur, et « Copier un lien » en donne une copie à quelqu'un. Avec `coli blocks`, ce sont des fichiers, et Enregistrer (Ctrl S) les écrit. Seul ton ordinateur peut ouvrir cette page, et elle s'arrête toute seule quand tu la fermes.

## Afficher et demander

```python coli
print("Hello")
print(1 + 2, "and", 3)          # plusieurs valeurs, séparées par un espace
write("no new line")            # comme print, mais sans aller à la ligne
print()
name = ask("Your name? ")       # la réponse est toujours un texte
print("Hello {name}, 2 + 2 = {2 + 2}")
age = number(ask("Your age? ")) # texte -> nombre
```

`{ }` dans un texte affiche une valeur. Pour une vraie accolade : `\{`. Ce qui suit `#` est un commentaire.

## Les valeurs

```python coli
a = 5                # nombre
b = 2.5              # nombre à virgule
ok = true            # true ou false
word = "hi"          # texte, avec " ou '
long = """
several
lines
"""
a, b = b, a          # échanger
a += 1               # aussi -= *= /= //= %= **=
```

Une variable garde toujours le même genre de valeur : un nombre reste un nombre, un texte reste un texte.

| Calcul | |
|---|---|
| `+ - *` | comme d'habitude |
| `/` | division (`7 / 2` donne `3.5`) |
| `//` et `%` | division entière et reste (`7 // 2` donne `3`, `7 % 2` donne `1`) |
| `**` | puissance |
| `== != < <= > >=` | comparer (`0 < x < 10` marche aussi) |
| `and or not` | et, ou, non |
| `in` | est dedans : `"a" in word`, `5 in 1 to 10` |

## Choisir et répéter

```python coli
x = 7
if x > 10
    print("big")
else if x > 5
    print("medium")
else
    print("small")

repeat 3
    print("hey")

for i in 1 to 5                # 1 2 3 4 5 : la fin est comprise
    print(i)

for i in 10 to 0 step -5       # 10 5 0
    print(i)

while x > 0
    x -= 1
    if x == 5
        continue               # passe au tour suivant
    if x == 2
        break                  # sort de la boucle
```

`repeat` tout seul répète sans fin, jusqu'à un `break`. Ce qui est « dedans » est décalé de 4 espaces.

En une ligne : `word = "big" if x > 10 else "small"`.

## Les listes

La première place est **0**. `-1` est la dernière.

```python coli
l = [3, 1, 2]
l.add(9)
print(l[0], l[-1], len(l))
l[0] = 10
print(l[1 to 2])               # un morceau, fin comprise
l.sort()
for x in l
    print(x)
for i, x in l                  # la place et la valeur
    print(i, x)
zeros = [0] * 100
doubles = [x * 2 for x in l]           # une nouvelle liste à partir d'une autre
small = [x for x in l if x < 5]        # n'en garder que certains
```

| | |
|---|---|
| `add(x)` `insert(place, x)` | ajouter à la fin, ou à une place |
| `remove(x)` `remove_at(place)` `pop()` `clear()` | enlever une valeur, une place, la dernière, tout |
| `sort()` `sort_by("life")` `reverse()` `shuffle()` | trier, trier des things, retourner, mélanger |
| `find(x)` | la place de x, ou -1 |
| `join(", ")` | coller en un texte |
| `copy()` | une copie séparée |

`b = a` ne copie pas une liste : les deux noms montrent la même. Utilise `a.copy()`.

## Les dictionnaires

```python coli
ages = {"bob": 12, "zoe": 30}
ages["max"] = 7
print(ages["bob"], ages.get("nobody", 0))   # get donne une valeur de secours
if "zoe" in ages
    print("found")
for name, age in ages
    print(name, age)
ages.remove("bob")
print(ages.keys(), ages.values(), len(ages))
```

Les clés sont des textes ou des nombres entiers.

## Les textes

```python coli
t = "Hello World"
print(t.upper(), t.lower(), len(t), t[0], t[0 to 4])
print(t.replace("World", "you"), t.split(" "), t.find("World"))
print(t.starts_with("He"), t.ends_with("d"), "  a ".trim(), "ab" * 3)
for letter in t
    write(letter, "")
print("score: " + 5)
```

`split()` sans rien entre les parenthèses coupe en mots, `lines()` coupe en lignes. Les accents et les emojis comptent pour une lettre.

## Les fonctions

```python coli
func greet(name, word = "Hello")     # word a une valeur par défaut
    print("{word} {name}")

func double(x)
    return x * 2

greet("Bob")
greet("Bob", word = "Bye")
print(double(4), double("ab"))       # marche avec tout ce qui se multiplie

score = 0
func win()
    global score                     # pour changer une variable du programme principal
    score += 10
win()
print(score)
```

Une fonction peut toujours *lire* les variables du programme principal. Pour les *changer*, il faut `global`.

## Les things

Une `thing` regroupe des valeurs et des fonctions. Chaque valeur a un point de départ.

```python coli
thing Player
    name = "?"
    life = 100
    items = []

    func hit(damage)
        life -= damage
        if life < 0
            life = 0

    func alive()
        return life > 0

a = Player("Bob")
b = Player(name = "Zoe", life = 50)
b.hit(60)
b.items.add("sword")
print(b.alive(), b)

players = [a, b]
players.sort_by("life")
print(players[0].name)
```

Dans la thing, on utilise directement `life`. `self` désigne la thing entière, par exemple pour la mettre dans une liste.

## Quand ça se passe mal

```python coli
try
    age = number(ask("Your age? "))
    print("In 10 years: {age + 10}")
catch error
    print("Sorry: {error}")

func pay(money, price)
    if price > money
        fail("not enough money")
    return money - price
```

Quand une ligne du `try` échoue, le programme saute au `catch`. Pour ne rien y faire, écris `pass` : c'est une ligne qui ne fait rien, utile partout où quelque chose viendra plus tard. `fail(...)` crée ta propre erreur. Sans `try`, une erreur arrête le programme avec un message clair.

Les mots des erreurs de Colibri peuvent changer d'une version à l'autre, et on peut les demander dans une autre langue : affiche-les, mais ne les compare pas. `if error == "can't divide by zero"` pourrait marcher chez toi et pas chez un ami. Vérifie plutôt avant, avec `is_number(...)`, `file_exists(...)` ou `if b != 0`. Le texte que tu donnes à `fail` ne change jamais : lui, tu peux le comparer.

## Beaucoup de choix : `match`

```python coli
key = "a"
x = 100
match key
    "left", "a"                  # l'une de ces valeurs
        x -= 5
    "right", "d"
        x += 5
    else                         # toutes les autres ; on peut ne pas le mettre
        print("?")

for age in [2, 9, 40]
    match age
        0 to 3: print("baby")    # la fin est comprise, et les lignes courtes peuvent rester ensemble
        4 to 17: print("child")
        else: print("adult")
```

La première valeur qui convient gagne, et seules ses lignes sont faites. Il n'y a rien à arrêter à la fin : un `break` quitte la boucle autour, comme dans un `if`. Pour les autres tests, comme `x > 10`, utilise `if`.

## Des fonctions comme valeurs

Le nom d'une fonction sans ( ), c'est la fonction elle-même. On peut la donner à une autre fonction, ou la garder dans une variable, une liste, un dictionnaire ou une thing. Avec ( ), on l'appelle.

```python coli
func double(x)
    return x * 2

func each(list, f)
    return [f(x) for x in list]
print(each([1, 2, 3], double), each(["one", "three"], len))

func jump()
    print("up!")
func crouch()
    print("down!")
actions = {"up": jump, "down": crouch}
actions["up"]()

func size(word)
    return -len(word)
words = ["fig", "banana", "kiwi"]
words.sort_by(size)              # trie avec ce que la fonction donne pour chacun
print(words)
```

`player.hit` marche aussi, et se souvient de quel joueur. Quand plusieurs fonctions peuvent venir au même endroit et que tu utilises leur résultat, elles doivent toutes donner la même sorte de valeur.

## Plusieurs fichiers

`use "tools"`, collé au bord gauche, apporte tout ce qu'il y a dans `tools.coli`, dans le même dossier : ses fonctions, ses things et ses variables. Un fichier utilisé plusieurs fois n'est ajouté qu'une fois.

Dans un plus gros programme, `import tools` est mieux : les noms restent dans leur boîte, donc deux fichiers peuvent avoir chacun leur `start`.

```python
import tools
import "parts/enemies" as bad       # un fichier dans un dossier, avec un nom plus court

tools.start()
boss = bad.Boss(life = 500)
print(tools.version)
```

On peut lire les variables d'un fichier importé, mais seules ses propres fonctions peuvent les changer.

## Paquets

Un paquet, c'est quelque chose de déjà fait à importer. On le récupère, puis on l'importe :

```sh
coli add table
```

```python
import table
table.show([["Zoe", "12"], ["Max", "7"]], "name, points")
```

| | |
|---|---|
| `coli find jeux` | chercher un paquet : les officiels, puis ceux de tout le monde |
| `coli add table` | un [paquet officiel](packages) : `table` `chart` `csv` `stats` `dates` `pattern` `terminal` `luck` `markdown` `tiles` |
| `coli add user/project` | le projet de n'importe qui sur GitHub |
| `coli add user/project@v1.2` | une version précise |
| `coli add` | reprendre tout ce qui est écrit dans `packages.txt` |
| `coli remove table` | l'enlever |

Les paquets vont dans le dossier `packages`, et `packages.txt` retient les versions exactes. Donne `packages.txt` avec ton programme : `coli add` reprend les mêmes paquets sur un autre ordinateur. Pour avoir la dernière version d'un paquet, ajoute-le encore une fois.

La page [Paquets](https://sh4rk0000.github.io/colibri/packages/) les montre tous, avec leurs fonctions et leur programme.

Un paquet est un programme comme le tien : il peut lire et effacer des fichiers. Personne ne vérifie ceux qui ne sont pas officiels, alors lis-les d'abord. `coli add` dit qui l'a fait, et combien de lignes il y a à lire.

**Fais le tien :** mets `hello.coli` dans un projet GitHub nommé `hello` (ou `coli-hello`). C'est tout : `coli add toi/hello`. S'il a besoin d'autres paquets, laisse son `packages.txt` à côté.

**Pour que les autres le trouvent :** sur la page de ton projet sur GitHub, clique sur la roue à côté de *About* et ajoute le sujet (topic) `colibri-package`. Un peu plus tard, il est dans `coli find` et sur la page Paquets.

## Utiliser tous les cœurs de l'ordinateur

Mets `parallel` devant une liste en une ligne, et tous les cœurs se partagent le travail. Les résultats reviennent dans le bon ordre.

```python coli
func work(n)
    total = 0
    for i in 1 to n
        total += i % 7
    return total

results = parallel [work(n * 1000) for n in 1 to 100]
print(sum(results))
```

Partager le travail ne coûte que quelques millionièmes de seconde, donc un jeu peut le faire à chaque image. Ça vaut le coup quand tous les tours ensemble prennent plus de temps que ça, ou attendent Internet : `pages = parallel [web.get(a) for a in addresses]`.

À l'intérieur, une fonction peut tout lire, mais elle ne peut changer que ce qu'elle a créé. Donne le résultat avec `return`. Colibri le vérifie, donc les cœurs ne peuvent jamais se gêner. Seul le vrai programme le vérifie : `coli step`, le pas à pas de Blockibri et la page pour essayer Colibri font les tours l'un après l'autre, et le laissent passer.

## Internet : `web`

```python
import web

page = web.get("https://example.com")
answer = web.post("https://example.com/form", "name=Zoe")
web.download("https://example.com/cat.png", "cat.png")
secret = web.get("https://example.com/me", {"Authorization": "Bearer 1234"})
print(web.encode("two words"))          # sans danger dans une adresse : two%20words
```

Une page qui ne répond pas est une erreur, que `try` peut rattraper. `web` utilise le programme `curl`, présent sur Windows, Mac et la plupart des Linux.

## Ton propre site web ou ton API

C'est pour cela que Colibri est fait d'abord. Un site attend quelqu'un, regarde ce qu'il veut, et répond :

```python
import web

site = web.serve(8000)
print("Ouvre {site.address}")
repeat
    page = site.next()                  # attend quelqu'un
    if page.path == "/"
        name = page.get("name", "toi")  # vient de /?name=Zoe, ou d'un formulaire
        page.answer("<h1>Salut {web.escape(name)}</h1>")
    elif page.path == "/score"
        page.json({"score": 12})
```

Mets toujours ce que les gens écrivent dans `web.escape` : sinon, quelqu'un pourrait glisser un programme dans ta page. Une page à laquelle tu ne réponds pas affiche « 404, this page doesn't exist ».

| | |
|---|---|
| `page.path` `page.method` | `"/score"`, et `"GET"` ou `"POST"` (un formulaire avec `method="post"`) |
| `page.get(name, start)` `page.all(name)` | une valeur de l'adresse ou d'un formulaire, toutes quand un nom revient plusieurs fois |
| `page.answer(html)` `page.text(t)` `page.json(x)` | la réponse. Un nombre après, c'est son statut : `page.answer("Désolé", 500)` |
| `page.redirect("/")` `page.not_found()` | aller à une autre page, cette page n'existe pas |
| `page.cookie(name)` `page.set_cookie(name, value, days)` | un texte que le navigateur du visiteur garde |
| `page.header(name)` `page.set_header(name, value)` | les lignes autour de la page |
| `page.body` `page.host` | ce qui a été envoyé, l'adresse du visiteur |
| `page.file(name)` `page.files(name)` | un fichier d'un formulaire, tous : voir plus bas |
| `site.files("public")` | donne tout seul les fichiers d'un dossier : `public/cat.png` est à `/cat.png` |
| `site.next(0.5)` | attendre une demi-seconde au plus : ensuite, `path` vaut `""` |

`web.serve(8000)` n'est visible que sur ton ordinateur. Pour laisser venir les autres : `web.serve(8000, everybody = true)`, et ils ouvrent `http://` suivi de l'adresse de ton ordinateur et de `:8000`. Un visiteur lent ne bloque jamais les autres. Une demande fait 10 Mo au plus (`max_mb = 200` pour plus), et les fichiers cachés et les liens du dossier ne sont jamais donnés.

Une erreur arrête tout le site, alors mets un `try` autour de ce qui dépend du visiteur :

```python
repeat
    page = site.next()
    try
        age = number(page.get("age"))
        page.answer("Dans 10 ans : {age + 10}")
    catch error
        print(error)
```

### Une vraie API

Elle garde des notes dans un fichier, répond en JSON, et dit ce qui ne va pas dans une demande cassée. Elle est dans [`examples/api.coli`](examples/api.coli) :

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

Le statut dit comment ça s'est passé : 201 pour quelque chose de nouveau, 404 quand il n'y a rien là, 400 quand la demande est fausse. [Le README](README.fr.md#la-mettre-sur-un-serveur) montre comment la mettre sur un serveur Linux : un seul fichier à copier.

Ce qui n'est pas encore là : une base de données SQL, les websockets, HTTP/2, et ce qu'il faut pour des comptes (rien ne protège un mot de passe, et `random` n'est pas fait pour des secrets). Un site travaille aussi sur une demande après l'autre : une page qui calcule longtemps fait attendre les autres.

Pour des pages, regarde [`examples/site.coli`](examples/site.coli) : un livre d'or.

### Les fichiers envoyés par les visiteurs

```python
make_folder("photos")
site = web.serve(8000, max_mb = 50)     # personne ne peut envoyer plus de 50 Mo à la fois
repeat
    page = site.next()
    if page.path == "/"
        page.answer("""
<form method="post" action="/photo" enctype="multipart/form-data">
<input type="file" name="photo"> <button>Envoyer</button>
</form>""")
    elif page.path == "/photo" and page.method == "POST"
        photo = page.file("photo")
        if photo.size > 0
            print(photo.save("photos/{photo.safe_name}"))
        page.redirect("/")
```

Le formulaire a besoin de son `enctype`. Les autres valeurs se lisent avec `page.get`, comme d'habitude.

| | |
|---|---|
| `page.file(name)` | le fichier qui a ce nom dans le formulaire ; sa `size` est 0 quand il n'y en a pas |
| `page.files(name)` | une liste, pour `<input type="file" multiple>` |
| `f.save(path)` | le garde, et donne son chemin : un deuxième `cat.png` devient `cat-2.png`. Avec `replace = true`, il prend la place de l'ancien |
| `f.size` `f.read()` | combien d'octets, ce qu'il y a dedans (pour un fichier de texte) |
| `f.safe_name` | son nom, sans rien de dangereux : toujours celui-là dans un chemin |
| `f.name` `f.type` | ce que dit le visiteur, `"../../cat.png"` et `"image/png"` : ça peut être un mensonge |

Garde un fichier avant de répondre : après, il n'est plus là. Jusque-là il est sur le disque et pas dans la mémoire, alors les gros fichiers ne posent pas de problème. `safe_name` donne `evil.html.txt` pour `evil.html` : une page envoyée par un inconnu ne doit pas devenir une page de ton site.

Regarde [`examples/photos.coli`](examples/photos.coli) : un album de photos.

### `https`

Avec `http`, n'importe qui sur le chemin (un café, un réseau) peut lire et changer ce qui passe. Avec `https`, personne ne peut.

```python
site = web.serve_https()                # https://localhost:8443, pour essayer sur ton ordinateur
```

Le reste est pareil. Un navigateur croit un site quand quelqu'un qu'il connaît a signé son *certificat*. Ici, personne ne l'a fait : le programme en fabrique un pour `localhost`, et le garde dans `localhost.crt` et `localhost.key`. Le navigateur affiche donc un avertissement. C'est normal pour tes propres essais : ouvre les détails et continue. Ne fais jamais ça sur un site qui n'est pas à toi, et ne le demande jamais à tes visiteurs.

**Un vrai site** a besoin d'un nom, comme `example.com`, qui mène à ton ordinateur ou à ton serveur. Le plus simple est de mettre devant le programme gratuit [Caddy](https://caddyserver.com). Il obtient un certificat, le renouvelle, et envoie `http` vers `https`. Ton programme ne change pas : il reste sur `web.serve(8000)`, que seul cet ordinateur peut voir.

```sh
caddy reverse-proxy --from example.com --to localhost:8000 --change-host-header
```

Alors `page.host` est toujours cet ordinateur, et l'adresse du visiteur est dans `page.header("X-Forwarded-For")`.

**Sans autre programme devant**, donne toi-même le certificat et sa clé :

```python
site = web.serve_https(443, certificate = "site.crt", key = "site.key", everybody = true, redirect = 80)
```

`redirect = 80` ouvre aussi le port de `http`, et envoie tout le monde de là vers `https`. Les deux fichiers sont relus quand ils changent, sans arrêt. Avec [certbot](https://certbot.eff.org), qui obtient des certificats gratuits :

1. Lance le site une première fois avec `web.serve_https(443, everybody = true, redirect = 80)`.
2. Dans un autre terminal : `certbot certonly --webroot -w DOSSIER -d example.com`, où `DOSSIER` est celui où tourne ton programme. Le site montre tout seul la preuve que certbot y laisse.
3. Relance-le avec `certificate = "/etc/letsencrypt/live/example.com/fullchain.pem"` et `key = "/etc/letsencrypt/live/example.com/privkey.pem"`. certbot les renouvelle, le site suit.

Sur Linux, les ports 80 et 443 et ces fichiers sont réservés à l'administrateur (`sudo`) : une raison de plus de préférer Caddy.

Colibri est jeune : avant qu'un site s'occupe d'argent, de santé ou des données de beaucoup de gens, fais-le regarder par un expert en sécurité, ou mets-le derrière un serveur connu comme Caddy.

`https` utilise [Mbed TLS](https://github.com/Mbed-TLS/mbedtls), avec TLS 1.2 et 1.3. Il n'est que dans les programmes qui utilisent `serve_https` (environ 250 Ko). Si tu donnes un tel programme à d'autres, donne [`LICENSES.txt`](LICENSES.txt) avec.

## Garder des choses entre deux lancements : `store`

```python
import store

scores = store.open("scores.db")
best = scores.get("zoe", 0)             # 0 quand rien n'est encore enregistré
scores.set("zoe", best + 10)
print(scores.get("zoe", 0))
```

Tout peut s'enregistrer : nombres, textes, listes, dictionnaires, things. Ce que donne `get` est du même genre que la valeur de départ que tu indiques.

```python
thing Player
    name = "?"
    life = 100
    items = []

p = scores.get("player", Player())
p.items.add("sword")
scores.set("player", p)                 # p est une copie : refais set pour garder ses changements

scores.add("log", "a new sword")        # un élément de plus dans une liste
for line in scores.list("log", "")      # "" montre ce qu'il y a dans la liste
    print(line)
```

| | |
|---|---|
| `set(name, value)` `get(name, start)` | enregistrer, lire |
| `add(name, item)` `list(name, example)` | une liste qui grandit : rapide, même quand elle est longue |
| `has(name)` `remove(name)` | savoir si c'est là, l'oublier |
| `names()` `names("player")` | tous les noms, ceux qui commencent par `player` |
| `close()` | la fin du programme le fait aussi |

Chaque `set` va tout de suite dans le fichier : un programme qui s'arrête ou qui plante ne perd rien. Si le courant est coupé, seuls les tout derniers instants peuvent manquer, et le fichier marche toujours. Un seul programme à la fois peut utiliser un fichier. Si tu ajoutes une valeur à une `thing`, ce qui était déjà enregistré reçoit son départ normal.

Si le disque a abîmé le fichier, `open` le dit. `store.repair("scores.db")` sauve alors tout ce qui se lit encore, et garde le fichier abîmé à côté.

## JSON : `json`

```python coli
import json

data = json.read("\{\"name\": \"Zoe\", \"friends\": [\{\"name\": \"Max\", \"age\": 12\}]\}")
print(data.text("name"), data.number("friends.0.age"))
for friend in data.items("friends")
    print(friend.text("name"))
if data.has("email")
    print(data.text("email"))

thing Save
    level = 3
    items = ["sword"]
print(json.write(Save()))               # n'importe quelle valeur, même une liste, un dictionnaire ou une thing
```

| | |
|---|---|
| `json.read(text)` `json.load(file)` | depuis un texte, depuis un fichier |
| `text(place)` `number(place)` `bool(place)` | une valeur, à un endroit comme `"friends.0.name"` |
| `items(place)` `keys(place)` | tout ce qu'il y a dans une liste, les noms d'un objet |
| `has(place)` `get(place)` | est-ce que ça existe, seulement cette partie |
| `json.write(x)` `json.save(file, x)` | vers un texte, vers un fichier |

## D'autres ordinateurs : `net`

Un message est une ligne de texte. Le serveur attend la prochaine nouvelle, de n'importe qui :

```python
import net

server = net.server(4000)
repeat
    client = server.next()
    if client.news == "joined"
        client.send("Welcome!")
    elif client.news == "message"
        server.send_all("somebody says {client.text}")
    elif client.news == "left"
        print("bye")
```

```python
import net

c = net.connect("192.168.1.20", 4000)
c.send("hello")
print(c.read())
c.close()
```

| | |
|---|---|
| `c.send(text)` `c.read()` | un message. Un texte de plusieurs lignes arrive en plusieurs messages : pour le garder entier, envoie-le en JSON |
| `c.write(text)` `c.read_some()` | exactement ces lettres, pour d'autres protocoles |
| `c.read(0.5)` `server.next(0.5)` | attendre une demi-seconde au plus : ensuite le texte, ou `news`, vaut `""` |
| `c.open` `c.host` `c.name` | toujours là ? son adresse, et un nom que tu choisis |
| `server.clients` `server.send_all(text)` | tout le monde |
| `net.server(4000, "127.0.0.1")` | seulement pour cet ordinateur |

Tous les ordinateurs de ton réseau peuvent rejoindre `net.server(4000)` : pratique pour jouer ensemble à la maison, mais n'importe qui sur ce réseau peut lui envoyer n'importe quoi. Pour faire des essais dans ton coin, ou pour un programme qui n'est que pour toi, utilise `net.server(4000, "127.0.0.1")`.

UDP est plus rapide, mais un paquet peut se perdre. Bien pour les positions dans un jeu :

```python
u = net.udp(5000)                       # sans nombre, le système en choisit un
u.send("192.168.1.20", 5000, "x=12")
p = u.read()
print(p.text, p.host, p.port)
```

## Fenêtres et jeux : `game`

```python coli
import game

game.open("My game", 800, 600)
x = 400
while game.running()                    # 60 fois par seconde, jusqu'à la fermeture
    if game.key("left")
        x -= 5
    if game.key("right")
        x += 5
    game.clear("black")
    game.circle(x, 300, 20, "red")
    game.text("Use the arrows", 20, 20)
```

| | |
|---|---|
| `clear(color)` | tout peindre |
| `rect(x, y, width, height, color, round = 8)` `circle(x, y, radius, color)` | formes |
| `line(x1, y1, x2, y2, color, thick)` | une ligne |
| `text(t, x, y, color, size)` `text_width(t, size)` | du texte |
| `image("cat.png", x, y, scale)` `image_width(file)` `image_height(file)` | une image PNG ou JPEG |
| `key("left")` `pressed("space")` | la touche est enfoncée, elle vient de l'être |
| `typed()` | les lettres tapées depuis la dernière image, avec n'importe quel clavier |
| `mouse_x()` `mouse_y()` `mouse_down()` `clicked()` `wheel()` | la souris ; aussi `clicked("right")` |
| `pad("a")` `pad_pressed("a")` `stick("x")` `has_pad()` | une manette |
| `sound("jump.wav")` `beep(440, 0.1)` | sons, plusieurs en même temps s'il le faut |
| `music("song.wav", volume = 0.5)` `stop_music()` | un son qui recommence à la fin |
| `full_screen()` `full_screen(false)` | le dessin grandit avec l'écran |
| `open(title, 800, 600, resize = true)` `width()` `height()` | une fenêtre que l'on peut agrandir |
| `touch(x1, y1, w1, h1, x2, y2, w2, h2)` | deux rectangles se touchent ? |
| `picture(colors, width, height)` | une liste de couleurs que tu as calculées, ligne par ligne (rouge \* 65536 + vert \* 256 + bleu), étirée à la fenêtre |
| `make_picture("heros", couleurs, largeur, hauteur)` | la même liste devient une image, que `image("heros", x, y)` montre |
| `triangles(coins, image)` | beaucoup de triangles à la fois, pour la 3D : voir plus bas |
| `pixel(x, y)` `close()` | la couleur d'un point, fermer la fenêtre |

(0, 0) est le coin en haut à gauche. Une couleur est un nom, ou `"#ff8800"`, ou `"#ff880080"` pour voir à travers. Regarde [`examples/flappy.coli`](examples/flappy.coli) pour un jeu entier.

**Les images** peuvent être tournées (en degrés), retournées, ou découpées. Pour une animation, mets les dessins côte à côte dans un seul fichier, dis combien il y en a, et choisis-en un avec `part`. Après le dernier, on revient au premier :

```python
game.image("cat.png", x, y, scale = 2, turn = 45)
game.image("walk.png", x, y, columns = 6, part = time() * 10, flip = true)   # 10 dessins par seconde
game.image("hero.png", x, y, scale = 4, smooth = false)                      # de gros carrés nets, pour le pixel art
```

Un fichier avec plusieurs lignes de dessins a aussi `rows` : `columns = 6, rows = 4, part = 13`.

**La 3D.** En 3D, tout est fait de triangles. Ton programme calcule où sont leurs coins dans la fenêtre, et `game.triangles` les remplit tous à la fois. Ce qui est proche cache ce qui est derrière, dans n'importe quel ordre. Chaque coin a 9 nombres : `x`, `y`, sa distance, rouge, vert, bleu (0 à 255), son opacité (0 à 1), et sa place dans l'image s'il y en a une (de 0 à 1, sinon écris 0) :

```python coli
import game

func coin(angle, y, couleur)                # un point qui tourne autour du milieu
    loin = 4 + sin(angle)
    return [200 + cos(angle) * 400 / loin, 150 + y * 400 / loin, loin] + couleur + [1.0, 0, 0]

game.open("Une pyramide", 400, 300)
sommet = [200.0, 60, 4, 255, 255, 255, 1, 0, 0]
while game.running()
    game.clear("black")
    coins = []
    for cote in 0 to 3
        angle = time() + cote * pi / 2
        coins += coin(angle, 0.5, [255.0, 60, 60]) + coin(angle + pi / 2, 0.5, [60.0, 60, 255]) + sommet
    game.triangles(coins)
```

Avec une distance de 0, un triangle est comme les autres dessins : il va par-dessus ce qui est déjà là. `light = true` ajoute ses couleurs à ce qui est derrière, pour une flamme ou une lampe. Regarde [`examples/nectar`](examples/nectar) pour un jeu 3D entier.

**La carte graphique.** Sur un Mac et dans une page web, c'est la carte graphique qui dessine ton jeu : des milliers d'images peuvent bouger à la fois. Il n'y a rien à changer dans le programme. Partout ailleurs, et quand il n'y a pas de carte utilisable, le processeur dessine la même chose. Lire beaucoup de points avec `pixel` à chaque image redonne ce travail au processeur. `game.has_card()` dit si la carte dessine : un gros jeu peut montrer moins de choses quand c'est faux. Si quelque chose s'affiche mal sur un ordinateur, `COLIBRI_CARD=0` devant la commande coupe la carte.

**Les manettes** ont les boutons `a b x y l r l2 r2 l3 r3 select start` et `left right up down` (la croix, ou le stick de gauche). `stick("x")` et `stick("y")` vont de -1 à 1, et `x2` et `y2` sont pour le stick de droite. Pour un deuxième joueur : `game.pad("a", 2)`. On peut les brancher pendant le jeu.

## Boutons et champs : `ui`

```python coli
import ui

ui.open("Hello", 320, 330)
name = ""
size = 20
loud = false
while ui.running()                      # jusqu'à la fermeture
    ui.label("Your name")
    name = ui.field(name)
    size = ui.slider(size, 10, 40)
    loud = ui.check("Louder", loud)
    if ui.button("Say hello", main = true)
        print("Hello {name}" + "!" * (3 if loud else 1))
    ui.label("Hello {name}", size = size)
```

Tout est redessiné chaque fois qu'il se passe quelque chose, une chose sous l'autre. Il n'y a pas de place à calculer, et rien à relier : un bouton dit s'il a été cliqué, un champ rend son texte.

| | |
|---|---|
| `title(t)` `label(t, size, color, align)` | un texte, sur plusieurs lignes s'il est long |
| `button(t)` `button(t, main = true)` | vrai quand on a cliqué ; `main` est en couleur, et Entrée dans un champ clique aussi dessus |
| `field(text, "hint")` `field(text, secret = true)` | un texte à changer |
| `check(t, on)` | une case à cocher |
| `slider(value, low, high, step)` | un nombre à déplacer |
| `list(items, chosen)` `menu(items, chosen)` | choisir, dans une liste ou dans un menu qui s'ouvre |
| `image("cat.jpg", height)` `line()` `space(20)` | une image, un trait, de la place |
| `columns(4)` `columns("2 1")` `columns(1)` | la suite va côte à côte, avec ces largeurs ; retour à la normale |
| `sides("1 2")` `next_side()` | deux piles côte à côte : passer à la suivante ou, après la dernière, revenir en dessous |
| `look("dark")` | sombre ou `"light"` (clair) |

Tab, Entrée, Espace et les flèches marchent partout, et une page trop longue défile. La fenêtre se repose quand il ne se passe rien. Pour une horloge ou quelque chose qui bouge, `ui.running(0.02)` revient au moins toutes les 0,02 seconde. Regarde [`examples/calculator.coli`](examples/calculator.coli).

## Toutes les fonctions prêtes à l'emploi

| | |
|---|---|
| `print` `write` `ask` | afficher, demander |
| `number(t)` `text(x)` `is_number(t)` | convertir, vérifier |
| `round(x)` `round(x, 2)` `floor` `ceil` `abs` | arrondir, valeur absolue |
| `min` `max` `sum` | sur une liste (`min` et `max` aussi sur plusieurs nombres) |
| `sqrt` `sin` `cos` `tan` `asin` `acos` `atan` `atan2` `exp` `log` `log10` `pi` | maths |
| `random(1, 6)` `random()` `pick(list)` | nombre entier, nombre entre 0 et 1, élément au hasard |
| `len(x)` | taille d'un texte, d'une liste, d'un dictionnaire |
| `wait(0.5)` `time()` `date()` | attendre, secondes, date et heure |
| `read_file(f)` `write_file(f, t)` `append_file(f, t)` `file_exists(f)` `delete_file(f)` | fichiers |
| `list_files(d)` `make_folder(d)` `folder_exists(d)` | dossiers |
| `color(t, "red")` `clear()` | colorer un texte (red, green, yellow, blue, pink, cyan, white, gray, bold), effacer le terminal |
| `fail("why")` | arrêter avec une erreur |
| `args()` `quit()` | mots donnés au lancement, arrêter |

## Le changer pendant qu'il marche

`coli watch app.coli` lance un programme, et le relance à chaque fois que tu l'enregistres. Les fichiers qu'il importe comptent aussi, et les images, les sons et les pages qu'il nomme.

- Tant qu'il y a une erreur, elle est montrée une fois, et la dernière version qui marchait continue.
- Une fenêtre se rouvre à la même place, et le clavier reste dans ton éditeur. Le programme repart de son début.
- Avec `web.serve`, les pages ouvertes se rechargent toutes seules.
- Ctrl+C arrête tout.

## Voir chaque ligne : pas à pas

`coli step app.coli` s'arrête avant chaque ligne, et montre les valeurs des variables. Une étoile veut dire qu'une valeur vient de changer.

```
    1  func twice(n)                                dans twice, appelée à la ligne 7
>   2      r = n * 2                                * n = 1
    3      return r                                 le programme principal
    4                                                 total = 0
    5  total = 0                                      i = 1
    6  for i in 1 to 3
    7      total += twice(i)
```

| | |
|:--|:--|
| Entrée, ou ↓ | la ligne suivante |
| `i`, ou → | dans la fonction que cette ligne appelle |
| `o` | sortir de cette fonction |
| `b`, ou ← | reculer : oui, on peut revenir en arrière |
| `12` puis Entrée | aller à la ligne 12 |
| `g` | continuer jusqu'à la fin, ou jusqu'à l'erreur. Une autre touche l'arrête en chemin |
| `q` | quitter |

Dans Blockibri, le bouton avec l'escalier fait pareil : le bloc qui marche s'allume, de la vitesse d'un escargot à celle d'un lièvre. Dans VS Code, choisis « Pas à pas » dans le menu à côté du bouton ▷, et clique dans la marge là où tu veux t'arrêter.

Pas à pas, un programme ne peut pas tout faire : les fichiers qu'il écrit restent en mémoire, `wait` n'attend pas, la fenêtre d'un jeu n'est pas montrée, et `web.serve`, `net` et `store` ne marchent pas.

## Voir ce qui est lent

`coli speed app.coli` lance un programme aussi vite que d'habitude, puis dit où passe le temps :

```
jeu.coli a duré 344 ms, avec 341 ms de travail.

  ligne 6    81%  █████████   if x in seen
  ligne 23   13%  ██          words.add("word {i}")
  ligne 15    4%  █           total += i * i % 7

Mémoire : 199 Mo utilisés. Elle a été nettoyée 2 fois, et ça a pris 2% du temps.
  ligne 23   99%   197 Mo  words.add("word {i}")

Pour aller plus vite :
  ligne 6   `seen` est une liste, donc `in` regarde ses éléments l'un après l'autre. Un dictionnaire trouve tout de suite : seen[x] = true pour y mettre x, puis `x in seen`
```

Le temps passé à attendre, une réponse ou `wait`, n'est pas du travail. Avec `parallel`, le travail de tous les cœurs s'additionne. Pour un jeu, tu as aussi le temps de chaque image, et les plus lentes : ferme la fenêtre pour voir le résultat. Ctrl+C marche aussi.

## Ranger ton programme

`coli tidy app.coli` met les espaces en ordre : 4 par niveau, un autour de `=` et `+`, un après une virgule, une ligne vide entre les longues fonctions. `coli tidy .` range tous les programmes d'un dossier.

Seuls les espaces et les lignes vides changent, jamais ce que fait le programme. Les commentaires et les nombres que tu as alignés restent alignés. S'il y a une erreur dans le programme, rien n'est écrit. `coli tidy --check .` dit seulement quels fichiers ne sont pas rangés.

## Partager ton programme

`coli build app.coli` crée `app-windows.exe`, `app-linux`, `app-linux-arm`, `app-mac` et `app-mac-intel`. Chacun marche seul, sans rien installer.

### Le mettre sur le web

`coli build --web game.coli` crée une seule page, `game.html`. Un double clic l'ouvre. Pour la donner à tout le monde, mets-la sur n'importe quel site : GitHub Pages, ou itch.io (type de projet : HTML). Elle marche dans les navigateurs sortis depuis 2022, sur téléphone aussi, presque aussi vite que sur un ordinateur.

- **Les fichiers.** Les images, les sons et les textes que ton programme nomme, comme `"bird.png"`, vont dans la page. Pour un dossier, le nom doit finir par un `/`, comme dans `"levels/{n}.txt"`. La commande dit ce qu'elle a mis dedans. `--with levels` ajoute un fichier ou un dossier. Les liens vers un autre endroit restent dehors : ce qu'il y a derrière est peut-être privé.
- **Ce que le programme garde**, avec `write_file` ou `store`, reste dans le navigateur de chaque joueur.
- **Sur un téléphone**, le doigt est la souris. Un jeu qui regarde les flèches, espace ou quelques lettres reçoit des boutons pour ces touches.
- Un programme sans fenêtre montre son texte dans la page, et `ask` marche.
- `web.get` ne lit que les sites qui le permettent. `net` et `web.serve` ne peuvent pas marcher dans une page : `coli build` te le dit.
- Un `parallel` utilise un seul cœur, et une fonction peut s'appeler elle-même environ 5000 fois de suite. Les navigateurs ne jouent les sons qu'après le premier clic ou la première touche.

## Bon à savoir

- Les noms comme `web` et `game` viennent avec Colibri : `import game` marche même à côté de ton propre `game.coli`. Pour le tien, écris `import "./game"`.
- Un nombre entier va jusqu'à environ 9 milliards de milliards. Au-delà, le programme s'arrête avec une erreur au lieu de donner un résultat faux.
- Les nombres à virgule affichent 15 chiffres au maximum.
- Une fonction que personne n'appelle n'est pas vérifiée entièrement. `coli check` te dit lesquelles.
- Colibri parle anglais sur tous les ordinateurs. Pour le français, ou un peu d'espagnol, mets `COLIBRI_LANG=fr` ou `COLIBRI_LANG=es` devant la commande : `COLIBRI_LANG=fr coli run app.coli`. Dans PowerShell : `$env:COLIBRI_LANG = "fr"`. Les programmes que tu fais l'écoutent aussi, et une page faite avec `COLIBRI_LANG=fr coli build --web game.coli` reste en français. Les pages web ont un menu pour ça, et VS Code le réglage `colibri.language`. Pour ajouter ta langue, traduis une copie de [`languages/fr.txt`](languages/fr.txt).
- Quelques erreurs ne se rattrapent pas, comme un ordinateur qui n'a plus de mémoire.
