import * as api from "../api";
import { playsMap } from "../runmap";
import { RunSetup } from "./Launcher";

export interface PlaybookLauncherProps {
  playbook: api.Playbook;
  play: string | null;
}

export function PlaybookLauncher(props: PlaybookLauncherProps) {
  const one = () => props.play;
  const plays = () =>
    props.playbook.plays.filter((saved) => one() === null || saved.name === one());
  return (
    <RunSetup
      map={playsMap(plays())}
      plays={plays()}
      start={(input, maxTurns, workspace, automatic) =>
        api.runPlaybook({
          playbook: props.playbook.name,
          ...(one() === null ? {} : { play: one() ?? "" }),
          input,
          max_turns: maxTurns,
          workspace,
          ...(automatic.plays.length > 0 ? { automatic: automatic.plays } : {}),
        })
      }
    />
  );
}
