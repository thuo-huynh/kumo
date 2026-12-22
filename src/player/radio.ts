/** Radio and Autoplay on the desktop: both only call Player actions. */
import { toApiError, type Track } from "../lib/api";
import { suggestionsWanted } from "../lib/queue";
import i18n from "../lib/i18n";
import { radioApi, type Seed } from "../lib/radio";
import { toast } from "../stores/ui";
import { usePlayer } from "./store";

/** Plays a radio, after `first` when it starts from a Track. A failure changes nothing. */
export async function startRadio(seed: Seed, first?: Track) {
  try {
    const found = await radioApi.radio(seed);
    if (!found.length) return toast(i18n.t("radio.nothing"), "error");
    usePlayer.getState().playQueue(first ? [first, ...found] : found, 0, { shuffle: false });
  } catch (error) {
    toast(i18n.t(`error.${toApiError(error).code}`), "error");
  }
}

/** Smart shuffle: suggestions for the Queue, among what is still to come. */
export async function enhanceQueue() {
  const { queue, activeQueue } = usePlayer.getState();
  try {
    const found = await radioApi.suggestions(queue.items, suggestionsWanted(queue));
    const now = usePlayer.getState();
    // Not onto a Queue that has changed while the source was answering.
    if (now.activeQueue !== activeQueue || now.queue.items !== queue.items) return;
    if (!found.length) return toast(i18n.t("radio.nothing"), "error");
    now.enhance(found);
  } catch (error) {
    toast(i18n.t(`error.${toApiError(error).code}`), "error");
  }
}
