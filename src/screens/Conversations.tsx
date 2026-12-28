import { Link } from "react-router";
import { Empty, Page } from "@/components/Page";
import { useHasModel } from "@/lib/llm";

export function Conversations() {
  // Topic suggestions and Scenario setup use the Default model; the Partner and Coach may have their own.
  const has = [useHasModel("default"), useHasModel("partner"), useHasModel("coach")];
  const ready = has[0] === undefined ? undefined : has.every(Boolean);
  return (
    <Page title="Conversations">
      {ready === false ? (
        <Empty>
          <Link to="/settings" className="text-brand hover:underline">
            Set up a model in Settings
          </Link>{" "}
          to start a Conversation.
        </Empty>
      ) : (
        <Empty>No Conversations yet.</Empty>
      )}
    </Page>
  );
}
