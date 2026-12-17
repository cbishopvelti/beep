defmodule BeepWeb.ResultsFilter do
  @moduledoc """
  The test type filter on Results and Graph, as the phone's (android/src/ui/results.rs): "All",
  then a chip a test type (`Beep.Results.types/1`) with its dots' colour. Tapping types shows
  theirs alone, as many as are lit; a tap on a lit one takes it off (the last one off is All
  again), and every type lit is All too. Picks are the types' keys, none for All.

  These run in the browser (the pages' actions), so they keep to plain lists. The pages keep the
  picks in the session (`:results_filter`), so Results and Graph share them.
  """

  use Hologram.Component

  prop(:types, :list, default: [])
  prop(:filter, :list, default: [])

  @doc "What tapping `tap` (`:all` or a type's key) does to the picks `filter`, of `keys`."
  def tap(_filter, :all, _keys), do: []

  def tap(filter, key, keys) do
    filter = if key in filter, do: List.delete(filter, key), else: filter ++ [key]
    if Enum.all?(keys, &(&1 in filter)), do: [], else: filter
  end

  @doc "Whether a result of type `key` shows with `filter` picked: all of them with none."
  def shows?(filter, key), do: filter == [] or key in filter

  @doc "The picks still in `keys` (a type whose results have all gone drops out)."
  def keep(filter, keys) when is_list(filter), do: Enum.filter(filter, &(&1 in keys))
  def keep(_filter, _keys), do: []

  def chip_class(on) do
    base = "btn btn-xs h-7 min-h-7 rounded-full px-3 font-normal"

    if on,
      do: base <> " btn-soft btn-primary border-primary",
      else: base <> " btn-outline border-base-300"
  end

  def template do
    ~HOLO"""
    {%if length(@types) >= 2}
      <div id="type-filter" class="flex flex-wrap gap-1.5">
        <button class={"type-chip type-all " <> chip_class(@filter == [])} aria-pressed={if @filter == [] do "true" else "false" end} $click={action: :filter, target: "page", params: %{key: :all}}>All</button>
        {%for t <- @types}
          <button class={"type-chip " <> chip_class(t.key in @filter)} data-type={t.key} title={t.name} aria-pressed={if t.key in @filter do "true" else "false" end} $click={action: :filter, target: "page", params: %{key: t.key}}><span class="inline-block size-2.5 rounded-full" style={"background-color: " <> t.color}></span>{t.label}</button>
        {/for}
      </div>
    {/if}
    """
  end
end
