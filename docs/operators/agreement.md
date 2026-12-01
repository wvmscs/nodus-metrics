# Agreement: sharing the state of a server with NodusRetis

French version: [`agreement.fr.md`](agreement.fr.md).

Between the operator of a Nostr relay or a Blossom server (« the operator ») and
NodusRetis. The operator takes part freely. It can stop at any time.

## 1. What the operator sends

- Only the metrics of the closed lists `relay` and `blossom` of `nodus-metrics-agent`
  (`nodus-metrics-agent lists relay`): numbers of connections, events, requests, sizes,
  times, version of the software.
- Never an IP address, an e-mail, a Nostr key, a user name, a content. The agent refuses a
  series that contains one. The receiver of NodusRetis applies the same list again.
- The operator sees exactly what leaves with `nodus-metrics-agent show`.

## 2. What NodusRetis does with it

- Watch the state of the network, find failures, plan new servers.
- Alert the operator, if the operator asks for it, when its server does not answer.
- Publish totals on the public page and in the open data (CC-BY-4.0).

## 3. Name or totals only

The operator chooses one, and can change it by asking:

- **Name**: the server appears under the operator's name on the public page.
- **Totals only**: the server counts in the totals, without its name.

## 4. Keeping

- The detailed series are kept 90 days on the private supervision of NodusRetis. Only the
  team of NodusRetis reads them.
- The public totals are kept without a limit.

## 5. Token

- NodusRetis gives one token for each operator. The token only allows sending.
- The operator keeps it secret. A lost token is replaced on request.

## 6. Stop

- The operator stops the agent at any time (see the guide). Nothing is sent after.
- On request, NodusRetis removes the token and erases the detailed series of the operator
  within 30 days. Published totals stay.

## 7. No obligation

No payment. No guarantee of service on either side.

Operator: ______________________ Name of the server (`instance`): ______________________

Choice: [ ] Name   [ ] Totals only   Contact for alerts (optional): ______________________

Date: ______________
