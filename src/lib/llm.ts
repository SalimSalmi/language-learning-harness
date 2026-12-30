import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import { commands, type Agent, type ModelRef, type Provider } from "@/bindings";

const llmKey = ["llm"] as const;

export const providerNames: Record<Provider, string> = {
  openai: "OpenAI",
  anthropic: "Anthropic",
  google: "Google",
  openrouter: "OpenRouter",
  ollama: "Ollama",
  lmstudio: "LM Studio",
};

export const agentNames: Record<Agent, string> = {
  default: "Default model",
  partner: "Partner",
  coach: "Coach",
  evaluator: "Evaluator",
  tutor: "Tutor",
};

export const useLlmSettings = () => useQuery({ queryKey: llmKey, queryFn: () => commands.llmSettings() });

/** Whether `agent`'s next call has a model to go to; false means "Set up a model in Settings". */
export function useHasModel(agent: Agent) {
  const s = useLlmSettings().data;
  return s ? s.models.some((m) => m.agent === agent && m.effective) : undefined;
}

/** Fetched from the Provider when its model field is used; failures just mean no suggestions. */
export const useModelNames = (provider: Provider | undefined) =>
  useQuery({
    queryKey: [...llmKey, "names", provider],
    queryFn: () => commands.listModels(provider!),
    enabled: !!provider,
  });

function useLlmMutation<T>(run: (arg: T) => Promise<null>) {
  const qc = useQueryClient();
  return useMutation({ mutationFn: run, onSuccess: () => qc.invalidateQueries({ queryKey: llmKey }) });
}

export const useSetProviderKey = () =>
  useLlmMutation(({ provider, key }: { provider: Provider; key: string }) => commands.setProviderKey(provider, key));
export const useSetProviderUrl = () =>
  useLlmMutation(({ provider, url }: { provider: Provider; url: string }) => commands.setProviderUrl(provider, url));
export const useRemoveProvider = () => useLlmMutation((provider: Provider) => commands.removeProvider(provider));
export const useSetModel = () =>
  useLlmMutation(({ agent, model }: { agent: Agent; model: ModelRef | null }) => commands.setModel(agent, model));

/** One tiny call with the agent's model. `onChunk` gets the reply as it streams in. */
export function testModel(agent: Agent, onChunk: (text: string) => void) {
  const channel = new Channel<string>();
  channel.onmessage = onChunk;
  return commands.testModel(agent, channel);
}
