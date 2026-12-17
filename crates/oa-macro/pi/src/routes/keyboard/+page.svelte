<script lang="ts">
    import { actionSettings } from "@openaction/svelte-pi";

    let keys = $derived($actionSettings.keys ?? "");
    let mode = $derived($actionSettings.mode ?? "Repeat");
    let interval = $derived($actionSettings.interval ?? 100);

    function updateKeys(event: Event) {
        const keys = (event.target as HTMLInputElement).value;
        $actionSettings = { ...$actionSettings, keys };
    }

    function updateMode(event: Event) {
        const mode = (event.target as HTMLSelectElement).value;
        $actionSettings = { ...$actionSettings, mode };
    }

    function updateInterval(event: Event) {
        const interval = parseInt((event.target as HTMLInputElement).value);
        // An empty box is not a number; keep the last one.
        if (interval > 0) {
            $actionSettings = { ...$actionSettings, interval };
        }
    }

    const field =
        "w-full rounded-lg border border-neutral-600 bg-neutral-700 px-3 py-2 text-sm text-neutral-300 outline-none";
</script>

<div class="space-y-4 text-neutral-200">
    <div class="grid grid-cols-[250px_1fr] items-center">
        <label for="keys" class="text-sm">Keys (pressed together)</label>
        <input id="keys" type="text" value={keys} onchange={updateKeys} placeholder="q e r" class={field} />
    </div>

    <p class="text-xs text-neutral-400">
        Separate with spaces or +. Letters, digits, f1-f12, shift, ctrl, alt, super,
        space, enter, tab, esc, up, down, left, right.
    </p>

    <div class="grid grid-cols-[250px_1fr] items-center">
        <label for="mode" class="text-sm">Mode</label>
        <div class="select-wrapper">
            <select id="mode" value={mode} onchange={updateMode} class="w-full">
                <option value="Repeat">Spam</option>
                <option value="Hold">Hold down</option>
            </select>
        </div>
    </div>

    <div class="grid grid-cols-[250px_1fr] items-center">
        <label for="interval" class="text-sm">Interval</label>
        <div class="flex items-center gap-2">
            <input id="interval" type="number" min="2" value={interval} onchange={updateInterval} class={field} />
            <span class="text-sm text-neutral-400 whitespace-nowrap">ms</span>
        </div>
    </div>
</div>
