import { Show, createUniqueId } from "solid-js";

import { Card } from "./Card";
import { Confirm } from "./Confirm";

export interface DeleteCardProps {
  thing: string;
  detail: string;
  held?: string | undefined;
  onDelete: () => Promise<void>;
}

export function DeleteCard(props: DeleteCardProps) {
  const heldId = createUniqueId();
  const held = () => props.held !== undefined;
  let deleting = false;
  const remove = async () => {
    if (deleting) return;
    deleting = true;
    try {
      await props.onDelete();
    } finally {
      deleting = false;
    }
  };
  return (
    <Card
      title={`Delete This ${props.thing}`}
      detail={props.detail}
      actions={
        <Confirm
          label="Delete"
          kind="danger"
          confirm={`Delete ${props.thing}`}
          disabled={held()}
          describedBy={held() ? heldId : undefined}
          onConfirm={() => void remove()}
        />
      }
    >
      <Show when={props.held}>
        {(why) => (
          <p id={heldId} class="card-detail">
            {why()}
          </p>
        )}
      </Show>
    </Card>
  );
}
