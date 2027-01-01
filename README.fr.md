# ad hoc & ab ante

[Read in English](README.md)

**L'accord avant la connexion.** Un protocole ouvert pour les personnes, les machines et les agents d'IA. On signe à deux ce qui peut passer, et jusqu'à quand. Chacun peut alors lancer ce que l'autre a préparé, et partir quand il veut.

<picture><source media="(max-width: 640px)" srcset=".github/visuels/poles-narrow-fr.svg"><img src=".github/visuels/poles-fr.svg" alt="Quatre réseaux sur les mêmes points. Centralisé : tout passe par un point. Décentralisé : tout passe par quelques points. Distribué : plusieurs chemins entre tous les points. Réversible : des groupes se forment, échangent dans les deux sens, puis se défont ; il ne reste que les points, et tout peut recommencer. Dessous, les douze mots des paquets s&#x27;allument chacun à leur étape, de listen à reversible."></picture>

Les trois premiers réseaux disent **par où passent les liens** (Paul Baran, 1964). Le quatrième, le nôtre, ajoute **le temps** : des groupes se forment, échangent, puis se défont. C'est un **rhizome**, sans centre obligé. *Sur le dessin, il ne reste à la fin que les points ; en vrai, chacun peut garder ce qu'il a lu.*

- **Un échange malgré la zéro rétention.** Chacun garde ses données chez lui, et choisit ce qu'il envoie. Seuls les sujets prévus par l'accord sont acceptés. Le protocole n'impose aucun serveur, pas même le nôtre. Par défaut, avec nos paquets, l'accord prévoit que rien n'est gardé après la fin. C'est un engagement : personne ne peut forcer l'autre à effacer. [Ce qui passe, ce qui reste ↓](#ce-qui-passe-ce-qui-reste)
- **Un serveur de poche, chacun son tour.** Chacun devient celui de l'autre, le temps de l'échange. Il surgit au bon moment (**ad hoc**), avec des règles fixées d'avance (**ab ante**).
- 📐 **Trois gestes partagés avec les mathématiques :** le miroir, l'acte qu'un autre vérifie, la réversibilité. [Le lien avec l'article *Présence, Convergence, Émergence* ↓](#-trois-gestes-partagés-avec-les-mathématiques)

> **Expérimental. N'y mettez rien de sensible.** Tout ce que cette page dit « essayé » l'a été par des programmes, sur un seul ordinateur, sauf un premier lien entre un vrai téléphone et une vraie tablette. Jamais encore avec de vraies IA. Aucun paquet publié, aucune relecture de sécurité indépendante.

[La clé](#la-clé--réversible) · [À quoi ça sert](#à-quoi-ça-sert) · [Le faire marcher](#le-faire-marcher) · [Comment ça fonctionne](#comment-ça-fonctionne) · [📐 En mathématiques](#-trois-gestes-partagés-avec-les-mathématiques) · [Où on en est](#où-on-en-est) · [Aller plus loin](#aller-plus-loin)

## La clé : réversible

<picture><source media="(max-width: 640px)" srcset=".github/visuels/reversible-narrow-fr.svg"><img src=".github/visuels/reversible-fr.svg" alt="Quatre images d&#x27;un même lien entre Alice et David. Un : ils signent un accord, avec un sujet et une fin. Deux : chacun peut lancer ce que l&#x27;autre a préparé, et la réponse revient. Trois : l&#x27;un part, ou l&#x27;heure arrive : le lien finit. Quatre : pour recommencer, il faut une nouvelle invitation et un nouvel accord. Une flèche ramène alors à la deuxième image. Ce qui a été lu reste lu."></picture>

Chacun prépare, chacun lance : l'échange marche dans les deux sens. Un lien fini ne se rouvre pas. Recommencer demande une nouvelle invitation et un nouvel accord.

## À quoi ça sert

<picture><source media="(max-width: 640px)" srcset=".github/visuels/uses-narrow-fr.svg"><img src=".github/visuels/uses-fr.svg" alt="Quatre cartes côte à côte. Inviter à jouer, sans compte : d&#x27;habitude, il faut un compte ; ici, chacun pose une carte à son tour, d&#x27;un appareil à l&#x27;autre ; les cartes que vous avez en main restent chez vous. Dépanner sans donner les clés : d&#x27;habitude, une clé ouvre trop ; ici, une technicienne relance un seul serveur et apprend que le disque est presque plein ; les mots de passe restent chez vous. Choisir ensemble sans donner son dossier : d&#x27;habitude, tout le dossier part ; ici, l&#x27;équipe demande ce qui vous ferait envie samedi, et ne reçoit que votre carte : le jardin, avec quelqu&#x27;un ; vos autres cartes restent chez vous. Négocier entre deux entreprises : d&#x27;habitude, on ouvre ses systèmes ; ici, votre IA demande 500 pièces pour lundi, celle du fournisseur en propose 300 lundi à 12 euros et le reste jeudi ; les marges et les stocks ne sont pas dans l&#x27;accord. Chaque lien a une fin."></picture>

*Ces quatre situations sont imaginées. L'accord, l'appel, le refus et la fermeture, eux, ont été essayés.*

- **Inviter à jouer.** D'habitude, chaque joueur crée un compte, et la partie passe par le serveur du jeu. Ici, votre invité scanne un code qui ne sert qu'une fois, et un seul sujet s'ouvre, le coup joué, dans les deux sens. Les règles du jeu restent à votre programme : le protocole ne les connaît pas. [Voir un essai proche](examples/two-devices/), où le code se tape
- **Dépanner.** D'habitude, on donne une clé qui ouvre trop, et on oublie de la reprendre. Ici, l'accord permet un seul sujet, jusqu'à une heure dite, et tout autre sujet est refusé. `close` arrête le lien, pas ce qui est déjà lancé. [Voir l'essai](quickstart/link.mjs)
- **Choisir ensemble.** D'habitude, on remet tout son dossier au groupe. Ici, vos cartes restent sur votre appareil. Vous préparez une fonction qui ne répond que pour la carte à montrer, et l'équipe la lance. Vous pouvez partir quand vous voulez, mais une carte lue reste lue. [Voir un essai proche](quickstart/link.mjs), qui compare deux notes
- **Négocier.** D'habitude, relier deux entreprises demande un long projet, ou d'ouvrir ses systèmes. Ici, chaque IA lance seulement ce que l'autre a préparé, après le oui d'une personne. Une offre reçue n'est pas un contrat : une personne décide. [Voir un essai proche](examples/open-functions/), où un seul côté demande

**Votre fonction fixe la limite.** Le protocole vérifie le sujet, pas ce qu'on demande : à elle de n'accepter que le geste prévu, de limiter ce qu'elle répond, et de compter les appels.

### Un cas voisin : une personne décide, le logiciel suit

Une facture est en retard.

1. **L'équipe demande** à une personne : relancer, ou attendre ?
2. **La personne décide**, et le logiciel de facturation apprend sa décision.
3. **Le logiciel renvoie le résultat**, en un mot : réussi, erreur ou refusé.

| | |
|---|---|
| **Ce que reçoit le logiciel** | des codes, dont un pour le dossier, jamais son contenu |
| **Ce qui part avec le résultat** | le nom de l'outil, le canal, le travail et sa version, et un identifiant opaque de la personne, ou le pseudo qu'elle a donné pour cet outil |
| **Ce qui change ici** | le logiciel se relie avec une clé donnée par l'équipe : pas d'accord signé à deux |
| **Ce qui a été essayé** | une simulation, avec des données inventées et un programme à la place de la personne, jamais entre deux vraies organisations. La clé et la relance elle-même n'y sont pas jouées |

## Le faire marcher

### En une commande

Il faut Python 3.9 ou plus, et Git. Ni compte, ni modèle d'IA.

```bash
git clone https://github.com/dieidos/ad-hoc_ab-ante
cd ad-hoc_ab-ante
python quickstart/run.py
```

La commande raconte une rencontre, étape par étape, en anglais. Deux agents n'y sont pas d'accord, et aucune réponse n'efface l'autre. Cet essai utilise les messages HTTP signés. Le lien en douze mots se lance [un peu plus loin ↓](#dautres-essais).

### Les douze mots

<picture><source media="(max-width: 640px)" srcset=".github/visuels/words-narrow-fr.svg"><img src=".github/visuels/words-fr.svg" alt="Les douze mots des paquets. Entrer. listen : j&#x27;attends l&#x27;autre côté. connect : j&#x27;ai lu terms : je dis oui, et je rejoins. S&#x27;accorder. publish : j&#x27;envoie sur un sujet : ça part à l&#x27;ouverture. subscribe : ma fonction, prête pour ce qui arrive sur un sujet. invite : ce que je lui donne pour venir. confirm : les mêmes six chiffres ? On compare de vive voix. Échanger. terms : sujets, heure de fin ; chacun lance ce que l&#x27;autre a ouvert. call : je lance la fonction que l&#x27;autre a ouverte, sa réponse revient. send : ma route : elle emporte le texte chiffré. receive : je donne au lien ce qui arrive par cette route. Sortir. close : je pars, seul, sans raison : le lien finit. reversible : recommencer : une nouvelle invitation, un nouvel accord. La route ne peut pas lire, si les six chiffres ont été comparés. Elle voit que quelque chose passe, et peut le retarder ou le couper. De la rencontre à l&#x27;échange, le lien est connecting : ce qu&#x27;on publie attend. Quand les deux ont confirmé, il est open : ça passe dans les deux sens. Il finit closed, par close, d&#x27;un seul côté, ou à l&#x27;heure que les deux ont signée. Le tout est réversible : lancer des deux côtés, partir seul, recommencer ensemble ; une ligne violette mène à la sortie, puis de reversible ramène au début. Ce qui a été lu reste lu. Pour revenir, il faut une nouvelle invitation."></picture>

Les mêmes mots servent en [Node](packages/link/node/), y compris dans [une page web](packages/link/node/README.md#in-a-page), en [Python](packages/link/python/) et en [Rust](crates/ad-hoc-ab-ante-link/).

### Dans votre code

**Envoyez le score, gardez le fichier.** Alice envoie son score. David garde son dossier, et ne renvoie qu'une réponse.

```js
import { connect, listen, terms } from "ad-hoc-ab-ante-link";

// Chez David : un seul sujet, pendant une heure
const david = listen({ terms: ["compare"], lasts: 3600, send: toAlice, confirm });
const check = (score) => (score === davidsScore ? "même note" : "à discuter");
david.subscribe("compare", check, { answers: true });
const invite = david.invite; // à donner à Alice

// Chez Alice
// montrez-lui l'accord, en phrases simples, et attendez son oui
if (!(await agree(terms(invite).says))) throw new Error("refusé");
const alice = connect(invite, { send: toDavid, confirm });
await alice.call("compare", 82, { timeout: 600_000 }); // "même note"
// alice.publish("file", "...") serait refusé : ce sujet n'est pas dans l'accord
alice.close(); // chacun peut partir, quand il veut
```

À vous d'écrire quatre fonctions. `agree` montre l'accord, et répond vrai seulement si la personne dit oui. `confirm` demande à chacun si l'autre lit les mêmes six chiffres. `toAlice` et `toDavid` envoient. Ce qui arrive, donnez-le au lien : `david.receive(text)`, `alice.receive(text)`. [L'exemple complet](packages/link/node/README.md)

**Accepter le lien ne revient pas à accepter chaque envoi.** L'accord fixe le cadre. C'est à votre application de demander, avant que quelque chose de personnel parte.

Une réponse en dit toujours un peu : en essayant tous les scores, Alice trouverait la note de David.

### L'intégrer

Les paquets se construisent depuis ce dépôt, à un commit fixé. **Aucun n'est encore publié sur npm, PyPI ou crates.io : si vous en trouvez un sous un de nos noms, il ne vient pas de nous.**

- **Relier deux programmes :** [Node](packages/link/node/README.md#build-it), [Python](packages/link/python/README.md#build-it) ou [Rust](crates/ad-hoc-ab-ante-link/README.md). Vous apportez la route : un WebSocket, une file, tout ce qui porte du texte dans l'ordre et signale un envoi raté. Entre deux réseaux, prévoyez un relais que les deux peuvent joindre.
- **Brancher un outil, avec ou sans serveur :** [les messages HTTP signés](packages/http/README.md). Le participant prêt à l'emploi refuse une adresse qui n'est pas en HTTPS, sauf sur le même ordinateur.

## Comment ça fonctionne

### Ce qui passe, ce qui reste

| | Pendant l'échange | Après la fin |
|---|---|---|
| **Votre fichier** | il ne bouge pas : l'autre lance votre fonction, et seule la réponse sort | toujours chez vous |
| **Le message** | il part chiffré, et ce qui est scellé a toujours la même taille | l'autre l'a lu, et peut l'avoir copié |
| **Le relais** | il porte le message, sans pouvoir le lire si vous avez comparé les six chiffres de vive voix | ce qu'il a retenu ne s'ouvre plus, une fois les clés effacées des deux côtés |
| **Les clés** | créées pour cette rencontre, gardées en mémoire | effacées par nos paquets à la fermeture, ou à l'heure de fin, sans que personne ait à agir. Des copies peuvent rester un temps en mémoire |

*Essayé avec deux participants dans un même programme : une fois le lien fini, on a cherché la phrase échangée. Elle n'était en clair ni dans notre relais d'exemple, ni dans la mémoire de nos modules, et rien n'avait été écrit dans le dossier de l'essai ni dans un journal. Les clés privées n'étaient plus dans nos modules. Ce que votre programme garde de son côté dépend de lui.*

### Le rhizome : se relier sans tronc commun

<picture><source media="(max-width: 640px)" srcset=".github/visuels/rhizome-narrow-fr.svg"><img src=".github/visuels/rhizome-fr.svg" alt="À gauche, un centre : tout ce que chacun envoie y monte et s&#x27;y accumule. Le centre s&#x27;arrête, tout s&#x27;arrête, et le stock y reste. À droite, un rhizome : huit participants échangent directement, chacun garde ses affaires. David part, ses liens tombent, les autres continuent, puis Alice et Inès signent un nouvel accord. Chaque lien porte un sujet et une fin."></picture>

Le mot vient de Gilles Deleuze et Félix Guattari (*Mille plateaux*, 1980) : dans un rhizome, tout point peut se relier à tout autre. Ils préviennent aussi qu'il peut avoir ses propres hiérarchies. Le protocole est conçu pour éviter la **capture**, à gauche, sans la rendre impossible : celui qui accueille garde un pouvoir, et les règles le disent.

### Ad hoc et ab ante : ce qui surgit lance ce qui était prêt

<picture><source media="(max-width: 640px)" srcset=".github/visuels/models-narrow-fr.svg"><img src=".github/visuels/models-fr.svg" alt="Alice et David sont reliés par un lien tenu, qui porte dans les deux sens. Chez chacun, une place pour ce qui arrive, ad hoc, et une fonction préparée à l&#x27;avance, ab ante. Le score d&#x27;Alice arrive chez David. Alice lance de l&#x27;extérieur la fonction préparée par David. La réponse revient chez Alice, et lance ce qu&#x27;elle avait préparé."></picture>

L'un prépare une fonction. Une fois l'accord passé, l'autre la lance de l'extérieur, au moment où il en a besoin.

### Une rencontre, de l'invitation à la séparation

<picture><source media="(max-width: 640px)" srcset=".github/visuels/meeting-narrow-fr.svg"><img src=".github/visuels/meeting-fr.svg" alt="Cinq temps. Alice et David se reconnaissent par six chiffres. Ils signent un accord, la zone s&#x27;ouvre. Le score passe avec le oui d&#x27;Alice, le fichier n&#x27;est pas dans l&#x27;accord : il reste. Une question préparée part vers les agents C et B. L&#x27;un dit oui, l&#x27;autre non, les deux avis restent. À la fin, le résultat convenu rejoint les deux carnets et les accès s&#x27;éteignent."></picture>

Chaque lien ouvre une **zone autonome temporaire** : un but, des règles, une fin. Les douze mots relient deux participants, et leur accord prévoit de ne rien garder, ou dit exactement ce qui peut rester. Le dessin montre une rencontre à plusieurs, où l'accord prévoit de garder le résultat, et rien d'autre : [notre essai à quatre](examples/four-participants/) demande plus de code. [Chacun signe](spec/15-agreement.md) pour ouvrir ou agrandir une zone : cela convient à quatre, pas à quarante. [Un départ ne se refuse pas](spec/16-leaving-and-closing.md) : si l'hôte le cache, le droit s'éteint seul après un délai connu.

### Chacun son tour d'accueillir

![Dans une zone, Alice accueille cette fois-ci, sans serveur obligé. Ce qu'elle apporte passe par son oui et rejoint le tableau commun. Une question préparée arrive à David, avec sa raison et son échéance. Il répond, ou non. Les deux avis restent. On observe la suite, puis on prépare la prochaine question. Au rendez-vous suivant, les rôles s'échangent.](.github/visuels/drawing-fr.svg)

Alice accueille cette fois-ci. Au prochain rendez-vous, ce sera David, ou Zoé.

### Des groupes naissent, se joignent, se séparent

<picture><source media="(max-width: 640px)" srcset=".github/visuels/groups-narrow-fr.svg"><img src=".github/visuels/groups-fr.svg" alt="Un territoire au bord troué. Une ligne de fuite entre, s&#x27;enroule autour de personnes et d&#x27;agents épars, et repart : quatre groupes prennent corps, l&#x27;un après l&#x27;autre. Une personne de chacun rejoint un centre, le temps de s&#x27;accorder, puis ce centre se défait. Fusion : deux groupes ouvrent une zone commune et gardent la leur. Augmentation : quelqu&#x27;un arrive, le groupe grandit. Fracture : une ligne de fuite traverse un groupe, deux membres la suivent hors du bord, où elle s&#x27;enroule : un autre groupe naît. À la fin, les zones se défont et chacun repart."></picture>

Un centre peut se former, à condition de se défaire. *Essayé : quatre programmes, dans deux zones. La scène entière n'a pas été jouée.*

### Chaque geste dit d'où il vient

<picture><source media="(max-width: 640px)" srcset=".github/visuels/trace-narrow-fr.svg"><img src=".github/visuels/trace-fr.svg" alt="Huit gestes se posent l&#x27;un après l&#x27;autre. Chacun garde son auteur et désigne celui sur lequel il s&#x27;appuie : il y répond, le vérifie, le conteste, le continue ou le soutient. Puis on remonte du résultat à la première question."></picture>

Les messages savent porter ce fil. Après la fin, il n'a le droit de rester que si l'accord le prévoit. Aucune application ne l'écrit encore.

### Un résultat voyage avec son reçu

Le **reçu** porte les empreintes de ce qui a été mesuré et du programme qui a mesuré, et comment. Il dit, d'après son auteur, sur quoi le résultat a été mesuré. Celui qui le reçoit, s'il a les mêmes pièces, peut refaire la mesure : il confirme, [en disant ce qu'il n'a pas vérifié](spec/17-the-loop.md#the-receipt), ou il conteste.

Les noms des pièces partent avec le reçu, et l'empreinte d'un petit fichier peut en laisser deviner le contenu : à dire à la personne avant d'envoyer.

## 📐 Trois gestes partagés avec les mathématiques

[*Présence, Convergence, Émergence* ↗](https://risen-learning.com/research/) étudie ces trois gestes en mathématiques ([le texte et ses calculs, sur Zenodo ↗](https://doi.org/10.5281/zenodo.24686158)). Le protocole les met en pratique, entre des personnes, des machines et des agents.

| Dans l'article | Dans le protocole |
|---|---|
| **Le miroir** : ce qui est identique des deux côtés se transmet | **L'accord** : les deux signent le même texte, et l'échange s'ouvre |
| **L'acte** : un autre le recalcule, puis l'accepte ou le refuse | **Le résultat et son reçu** : un autre programme, avec les mêmes pièces, refait la mesure, puis confirme ou conteste |
| **Réversible** : ce que l'une des deux parties scelle, l'autre le déclenche de l'extérieur et le rouvre | **Réversible** : ce que l'un prépare, l'autre le lance de l'extérieur, dans les deux sens. Une fois le lien fini, recommencer demande un nouvel accord |

## Où on en est

### Essayé

- 📱 **Un vrai téléphone et une vraie tablette**, sur le même Wi-Fi : les mêmes six chiffres, des messages dans les deux sens, et l'un voit que l'autre est parti.

Par des programmes, sur un seul ordinateur :

- ✅ **Trois langages** donnent les mêmes messages sur nos fichiers d'essai, et se relient deux à deux avec les douze mots, dans les deux sens.
- ✅ **Windows et Linux** : la vérification complète passe sur les deux.
- ✅ **Un hôte s'arrête et repart**, s'il a choisi d'enregistrer : dans l'essai, aucun message n'est perdu, aucun n'arrive deux fois.
- ✅ **Quatre rôles**, joués par des programmes : l'un part, les autres continuent.
- ✅ **Un résultat et son reçu**, contrôlés par un autre programme : le bon est confirmé ; un autre résultat, ou un reçu fait sur un autre fichier, est contesté.

### Pas encore

- 👥 **Deux personnes**, chacune avec son téléphone.
- 🤖 **Deux IA**, sur Internet.
- ✍️ **Une version écrite par d'autres.**
- 🔍 **Une relecture de sécurité indépendante.**

### À savoir avant d'essayer

- ✋ **Celui qui accueille peut refuser, retarder ou couper.** Il peut parfois lire : l'accord le dit. À plusieurs, vous le croyez quand il dit qui est qui.
- 📄 **La porte vérifie le genre de message, pas ce que son texte contient.** Un fichier collé dans un texte passerait, avec votre oui.
- 👀 **Ce qui a été lu peut être copié.** Partir jette aussi ce que le lien n'a pas encore remis à votre route. Ce qui lui est remis ne se rattrape pas.
- 🙋 **Une signature n'est pas un consentement.** Votre application doit demander à la personne. Un agent doit s'en tenir à son mandat : le protocole ne le vérifie pas.
- 🎟️ **Une invitation ne sert qu'une fois si votre programme retient celles qui ont servi**, même après un redémarrage.
- ⏱️ **Une coupure ne prévient pas.** Le lien paraît encore ouvert : fixez un délai à vos appels. `NotSent` : l'appel n'est pas parti. `Timeout` : personne ne sait s'il a été exécuté, vérifiez avant de redemander.
- 🔢 **Les six chiffres reconnaissent un appareil**, pas une identité civile. Comparez-les de vive voix, jamais dans la discussion qui a porté le lien. Entre deux machines, personne ne les compare : celui qui transporte les messages pourrait se mettre entre les deux.
- 📡 **Le relais voit passer les messages**, et peut les retarder ou les couper. Celui de notre essai les retient chiffrés en mémoire, même lus, et les perd quand il s'arrête.
- 🌐 **Sur un réseau que vous ne maîtrisez pas**, la page elle-même peut être changée avant de vous parvenir : les six chiffres ne protègent alors plus rien.

## Aller plus loin

### D'autres essais

| Ensuite | Lancer |
|---|---|
| Une rencontre en douze mots : l'accord, les six chiffres, un appel, un sujet refusé, un départ | [`node quickstart/link.mjs`](quickstart/link.mjs), après `python packages/build.py`. Demande Node 20 ou plus, Rust et sa cible WebAssembly : `rustup target add wasm32-unknown-unknown` |
| L'un part, les autres continuent | `python examples/shared-blackboard/mesh.py` |
| Fermer une zone, en ouvrir une autre | `python examples/shared-blackboard/lifecycle.py` |
| [Deux appareils](examples/two-devices/README.md) | chez vous, jamais sur un wifi public : cet essai passe en HTTP simple. Arrêtez-le ensuite (Ctrl C). Demande Rust et wasm-pack |

### Juste du WebSocket, un abonnement, ou WAMP ?

Non. Un WebSocket transporte, un abonnement diffuse. [WAMP ↗](https://wamp-proto.org/) réunit déjà l'abonnement et l'appel de fonctions à distance, autour d'un routeur auquel tous se connectent.

Avec le paquet `link`, tout part d'un **accord signé par les deux côtés** : qui entre, ce qui peut passer, quand cela finit, ce qui est gardé. Aucun routeur commun n'est imposé, chacun peut partir seul, et recommencer demande un nouvel accord. L'accord peut voyager sur votre WebSocket, il ne le remplace pas. [Ce qui le distingue d'un abonnement](spec/07-three-cousins.md)

- **Fait pour** deux personnes, deux machines ou deux agents d'IA qui n'ont pas le même propriétaire, ou un mélange des trois, le temps d'une tâche.
- **Pas fait pour** diffuser à grande échelle, ni pour qui doit archiver tous ses échanges, ni pour deux programmes que vous contrôlez déjà : un outil classique suffit.

### Où trouver quoi

[`quickstart`](quickstart/) essayer · [`examples`](examples/) voir des cas · [`packages`](packages/) intégrer · [`integrations`](integrations/) brancher n8n, Make ou Zapier · [`spec`](spec/) lire les règles · [`conformity`](conformity/) vérifier une autre version · [`crates`](crates/) lire le moteur en Rust · [`tools`](tools/) contrôler le dépôt

### Les spécifications

![Les 19 chapitres rangés en cinq groupes : comprendre, rencontrer, travailler, transporter, vérifier.](.github/visuels/chapters-fr.svg)

- **Comprendre** · [Le rhizome](spec/11-rhizome.md) · [Trois cousins](spec/07-three-cousins.md) · [Le dessin](spec/00-sketch.md)
- **Rencontrer** · [La rencontre](spec/14-meeting.md) · [L'accord](spec/15-agreement.md) · [Le lien](spec/19-link.md) · [Partir, fermer](spec/16-leaving-and-closing.md)
- **Travailler** · [Le cœur](spec/02-core.md) · [La boucle](spec/17-the-loop.md) · [Les espaces](spec/04-spaces.md)
- **Transporter** · [Par HTTP](spec/12-http-binding.md) · [Lecture tenue](spec/13-held-read.md) · [L'enveloppe](spec/10-envelope.md) · [Par MCP](spec/03-mcp-binding.md) · [Héberger](spec/18-hosting.md)
- **Vérifier** · [Conformité](spec/05-conformity.md) · [Banc d'essai](spec/08-conformity-bench.md) · [Amender](spec/06-amendments.md) · [Dépendre](spec/09-access.md)

### Écrire votre version

Choisissez un chapitre, écrivez-le sans ouvrir notre code, rejouez les [fichiers d'essai](conformity/). Dites-nous où vous avez dû deviner. Pour comparer ensuite, voici les nôtres :

| | Messages | Rencontre et accord | Accueil |
|---|---|---|---|
| **[Rust](crates/)** 1.75+ | [`ad-hoc-ab-ante-http`](crates/ad-hoc-ab-ante-http/) | [`ad-hoc-ab-ante-link`](crates/ad-hoc-ab-ante-link/) | [`ad-hoc-ab-ante-host`](crates/ad-hoc-ab-ante-host/) |
| **[TypeScript](packages/)**, Node.js 22.6+ | [`ad-hoc-ab-ante-http`](packages/http/node/src/) | [`ad-hoc-ab-ante-link`](packages/link/node/) | [`ad-hoc-ab-ante-host`](packages/host/node/src/index.ts) |
| **[Python](packages/)** 3.9+ | [`ad-hoc-ab-ante-http`](packages/http/python/) | [`ad-hoc-ab-ante-link`](packages/link/python/) | [`ad-hoc-ab-ante-host`](packages/host/python/) |

La rencontre a un seul moteur, en Rust : les paquets `ad-hoc-ab-ante-link` de Node et de Python l'embarquent.

---

Huit schémas de cette page bougent. Versions fixes : [pôles](.github/visuels/poles-still-fr.svg) · [réversible](.github/visuels/reversible-still-fr.svg) · [mots](.github/visuels/words-still-fr.svg) · [rhizome](.github/visuels/rhizome-still-fr.svg) · [modèles](.github/visuels/models-still-fr.svg) · [rencontre](.github/visuels/meeting-still-fr.svg) · [groupes](.github/visuels/groups-still-fr.svg) · [fil](.github/visuels/trace-still-fr.svg).

Un protocole de [dieidos ↗](https://dieidos.io/) · [Licence MIT](LICENSE) · spécification 1.0.0 · contact@dieidos.io. Pour signaler une faille, suivez [`SECURITY.md`](SECURITY.md) : jamais dans un ticket public.
