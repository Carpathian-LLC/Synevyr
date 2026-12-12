import * as api from "../api";
import { workflowMap } from "../runmap";
import { RunSetup } from "./Launcher";

const NONSTOP = "Every box runs on its own. You Decide takes the first arrow that matches.";

export interface WorkflowLauncherProps {
  workspace: number;
  workflow: api.WorkflowSpec;
}

export function WorkflowLauncher(props: WorkflowLauncherProps) {
  return (
    <RunSetup
      map={workflowMap(props.workflow)}
      nonstop={NONSTOP}
      start={(input, maxTurns, _workspace, automatic) =>
        api.runWorkflow({
          workspace: props.workspace,
          workflow: props.workflow.name,
          input,
          max_turns: maxTurns,
          ...(automatic.all ? { automatic: true } : {}),
        })
      }
    />
  );
}
