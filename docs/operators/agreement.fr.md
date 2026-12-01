# Accord : partager l'état d'un serveur avec NodusRetis

Version anglaise de référence : [`agreement.md`](agreement.md).

Entre l'exploitant d'un relais Nostr ou d'un serveur Blossom (« l'exploitant ») et
NodusRetis. L'exploitant participe librement. Il peut arrêter à tout moment.

## 1. Ce que l'exploitant envoie

- Seulement les métriques des listes fermées `relay` et `blossom` de
  `nodus-metrics-agent` (`nodus-metrics-agent lists relay`) : nombres de connexions,
  d'événements, de requêtes, tailles, durées, version du logiciel.
- Jamais d'adresse IP, d'e-mail, de clé Nostr, de nom d'utilisateur, de contenu. L'agent
  refuse une série qui en contient. La réception de NodusRetis applique à nouveau la même
  liste.
- L'exploitant voit exactement ce qui part avec `nodus-metrics-agent show`.

## 2. Ce que NodusRetis en fait

- Suivre l'état du réseau, trouver les pannes, prévoir de nouveaux serveurs.
- Prévenir l'exploitant, s'il le demande, quand son serveur ne répond plus.
- Publier des totaux sur la page publique et dans les données ouvertes (CC-BY-4.0).

## 3. Nom ou totaux seulement

L'exploitant choisit, et peut changer sur demande :

- **Nom** : le serveur apparaît sous le nom de l'exploitant sur la page publique.
- **Totaux seulement** : le serveur compte dans les totaux, sans son nom.

## 4. Conservation

- Les séries détaillées sont gardées 90 jours sur la supervision privée de NodusRetis.
  Seule l'équipe de NodusRetis les lit.
- Les totaux publics sont gardés sans limite.

## 5. Jeton

- NodusRetis donne un jeton par exploitant. Le jeton permet seulement d'envoyer.
- L'exploitant le garde secret. Un jeton perdu est remplacé sur demande.

## 6. Arrêt

- L'exploitant arrête l'agent quand il veut (voir le mode d'emploi). Plus rien ne part.
- Sur demande, NodusRetis retire le jeton et efface les séries détaillées de l'exploitant
  sous 30 jours. Les totaux publiés restent.

## 7. Sans obligation

Aucun paiement. Aucune garantie de service, d'un côté ni de l'autre.

Exploitant : ______________________ Nom du serveur (`instance`) : ______________________

Choix : [ ] Nom   [ ] Totaux seulement   Contact pour les alertes (facultatif) : ______________________

Date : ______________
