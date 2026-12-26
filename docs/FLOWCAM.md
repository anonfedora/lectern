# Connecting FlowCam

Lectern and FlowCam don't talk to each other. They meet in OBS, so either can be updated or restarted alone.

## Works today, nothing to write
Add FlowCam to an OBS scene with its plugin, then put the Lectern Browser source above it.

## "You're live" light on the phone (to build in FlowCam)
The FlowCam plugin is already inside OBS, and OBS tells every source when it goes on air. No network code, and it works without Lectern.

In the plugin's `obs_source_info`:

| Callback | When | Send to the phone |
|---|---|---|
| `activate` | The source is in the picture going out | `live` |
| `deactivate` | It has left that picture | `off` |
| `show` | It is visible anywhere, preview included | `ready` |
| `hide` | It is visible nowhere | `off` |

Send it back over the connection FlowCam already has:

```json
{"type": "tally", "state": "live"}
```

Rules worth keeping:
- These callbacks run on OBS's own threads. Put the message in a queue and return at once. Never touch the network there.
- Send the current state again whenever the phone reconnects, and every 5 seconds. If the phone hears nothing for 12 seconds it should turn the light off, not leave it red.
- On the phone: red border and the word "LIVE", so it doesn't depend on colour alone.

## Prompt for that work
Put both folders side by side, open the parent folder in Claude Code, and paste:

> There are two projects here: `lectern` and FlowCam. Read lectern/docs/FLOWCAM.md and lectern/docs/STREAMING.md, then find FlowCam's OBS plugin and its phone connection. Add the "You're live" light as described, changing only FlowCam. Follow FlowCam's own style. Then set up an OBS scene with FlowCam and Lectern's words together and tell me what you could not test.

## Measure before putting live camera on the projector
Film a phone stopwatch with FlowCam and photograph the stopwatch and OBS's picture together. The difference is the delay. Above roughly 100 ms, people in the room will notice lips and sound drifting apart.
