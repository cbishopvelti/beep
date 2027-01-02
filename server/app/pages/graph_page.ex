defmodule BeepWeb.GraphPage do
  @moduledoc """
  Your results over time: a dot a result, across by when and up by where its score is in levels or
  by a heart rate (the average, the hard part's or the highest), coloured by test type, as the
  phone's Progress page (`BeepWeb.Graph` works it out). Above it, the test type filter
  (`BeepWeb.ResultsFilter`, shared with Results), what it goes up by, and the dates it covers:
  chips for the last month, 3 months, 6 months, year or all of them, and From and To boxes for
  any other. A dot clicked shows its result under the chart, or each of them when it's several that
  lie over one another (it's split in slices then). It follows the phones' syncs
  without a reload, as Results does.
  """

  use Hologram.Page

  alias Beep.Accounts
  alias Beep.Results
  alias Beep.Results.TestType
  alias BeepWeb.Graph
  alias BeepWeb.HeartPage
  alias BeepWeb.ResultsFilter
  alias BeepWeb.ResultsPage

  route("/graph")

  layout(BeepWeb.MainLayout, page_title: "Graph")

  middleware(BeepWeb.RequireUser)

  state(:results, :list)
  state(:types, :list)
  state(:filter, :list)
  state(:metrics, :list)
  state(:metric, :string)
  state(:ranges, :list)
  state(:range, :string)
  state(:from, :any)
  state(:to, :any)
  state(:chart, :map)
  state(:picked, :list)
  state(:seq, :integer)

  def init(_params, component, server) do
    user = get_stash(server, :current_user)
    list = Results.list(user.id)
    {results, types} = ResultsPage.load(list)
    metric = metric(get_session(server, :graph_metric))
    filter = ResultsPage.saved_filter(server, types)
    dates = get_session(server, :graph_dates) || %{}
    range = if dates["range"] in range_keys(), do: dates["range"], else: "all"
    from = dates["from"]
    to = dates["to"]
    chart = chart(user.id, list, filter, {range, from, to}, metric)

    component =
      component
      |> put_state(:results, results)
      |> put_state(:types, types)
      |> put_state(:filter, filter)
      |> put_state(:metrics, for({key, label} <- Graph.metrics(), do: %{key: key, label: label}))
      |> put_state(:metric, metric)
      |> put_state(:ranges, for({key, label} <- Graph.ranges(), do: %{key: key, label: label}))
      |> put_state(:range, range)
      |> put_state(:from, chart.from)
      |> put_state(:to, chart.to)
      |> put_state(:chart, chart)
      |> put_state(:picked, [])
      |> put_state(:seq, 0)

    {component, put_subscription(server, Results.channel(user.id))}
  end

  # One of the metrics' keys: the level, for anything else.
  defp metric(key),
    do: if(List.keymember?(Graph.metrics(), key, 0), do: key, else: "level")

  defp range_keys, do: Enum.map(Graph.ranges(), &elem(&1, 0)) ++ ["custom"]

  def template do
    ~HOLO"""
    <h1 class="text-2xl font-semibold">Graph</h1>
    {%if @results == []}
      <div id="no-results" class="mt-6 rounded-box border border-base-300 p-4">
        <p>No results yet.</p>
        <p class="mt-2 text-sm text-base-content/70">When your phones sync results here, they show on this graph over time.</p>
      </div>
    {%else}
      <div class="mt-6"><ResultsFilter types={@types} filter={@filter} /></div>
      <div id="metric-filter" class="mt-3 flex flex-wrap items-center gap-1.5">
        {%for m <- @metrics}
          <button class={"metric-chip " <> ResultsFilter.chip_class(@metric == m.key)} data-metric={m.key} aria-pressed={if @metric == m.key do "true" else "false" end} $click={:metric, metric: m.key}>{m.label}</button>
        {/for}
      </div>
      <div id="range-filter" class="mt-3 flex flex-wrap items-center gap-1.5">
        {%for r <- @ranges}
          <button class={"range-chip " <> ResultsFilter.chip_class(@range == r.key)} data-range={r.key} aria-pressed={if @range == r.key do "true" else "false" end} $click={:range, range: r.key}>{r.label}</button>
        {/for}
        <div id="date-range" class={dates_class(@range == "custom")}>
          <label for="date-from" class="text-base-content/70">From</label>
          <input id="date-from" type="date" class="date-box" value={@from} max={@to} $change={:date, which: :from} />
          <label for="date-to" class="text-base-content/70">to</label>
          <input id="date-to" type="date" class="date-box" value={@to} min={@from} $change={:date, which: :to} />
        </div>
      </div>
      <div class="mt-4 rounded-box border border-base-300 p-3">
        <div class="flex items-baseline">
          <span id="graph-count" class="font-semibold">{count_text(@chart.count)}</span>
          <span class="ml-auto text-xs text-base-content/60">{@chart.unit}</span>
        </div>
        <svg id="graph" class="mt-1 block h-auto w-full select-none" viewBox={"0 0 #{@chart.width} #{@chart.height}"} role="img" aria-label={"Results over time, by " <> @chart.unit}>
          {%for t <- @chart.y_ticks}
            {%if @chart.zones == []}
              <line x1={@chart.plot.left} x2={@chart.plot.right} y1={t.y} y2={t.y} stroke="currentColor" stroke-opacity="0.12" />
            {/if}
            <text x={@chart.plot.left - 6} y={t.y + 4} text-anchor="end" font-size="13" fill="currentColor" fill-opacity="0.6">{t.label}</text>
          {/for}
          {%for zone <- @chart.zones}
            <g class={"graph-zone " <> HeartPage.zone_class(zone.zone)}>
              <line x1={@chart.plot.left} x2={@chart.plot.right} y1={zone.y} y2={zone.y} stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="0 4" />
              <text x={@chart.plot.left - 6} y={zone.y + 4} text-anchor="end" font-size="13" fill="currentColor">{zone.bpm}</text>
              <text x={@chart.plot.right + 10} y={zone.y + 4} font-size="13" fill="currentColor">{zone.name}</text>
            </g>
          {/for}
          {%for t <- @chart.x_ticks}
            <line x1={t.x} x2={t.x} y1={@chart.plot.bottom} y2={@chart.plot.bottom + 4} stroke="currentColor" stroke-opacity="0.4" />
            <text x={t.x} y={@chart.plot.bottom + 18} text-anchor="middle" font-size="13" fill="currentColor" fill-opacity="0.6">{t.label}</text>
          {/for}
          <line x1={@chart.plot.left} x2={@chart.plot.right} y1={@chart.plot.bottom} y2={@chart.plot.bottom} stroke="currentColor" stroke-opacity="0.4" />
          {%if @chart.count == 0}
            <text id="graph-none" x={(@chart.plot.left + @chart.plot.right) / 2} y={(@chart.plot.top + @chart.plot.bottom) / 2} text-anchor="middle" font-size="14" fill="currentColor" fill-opacity="0.6">{@chart.none}</text>
          {/if}
          {%for d <- @chart.dots}
            <g class="graph-dot cursor-pointer" data-ids={Enum.join(d.ids, " ")} $click={:pick, ids: d.ids}>
              <title>{d.title}</title>
              <circle cx={d.x} cy={d.y} r={d.r} fill={d.color} />
              {%for s <- d.slices}<path class="graph-slice" d={s.d} fill={s.color} />{/for}
              {%for l <- d.lines}<line class="graph-split" x1={d.x} y1={d.y} x2={l.x} y2={l.y} stroke="white" stroke-width="1.5" />{/for}
              <circle cx={d.x} cy={d.y} r={if picked?(d, @picked) do d.r + 2 else d.r end} fill="none" stroke={if picked?(d, @picked) do "currentColor" else "white" end} stroke-width={if picked?(d, @picked) do 2 else 1.5 end} />
            </g>
          {/for}
        </svg>
        {%if @chart.zones != []}
          <p id="graph-zones" class="mt-1 text-sm text-base-content/70">The dotted lines are where each heart rate zone begins, from the maximum heart rate in the phone app's Settings.</p>
        {/if}
        {%if length(@types) == 1}
          <p class="mt-1 flex items-center gap-1.5 text-sm"><span class="inline-block size-2.5 rounded-full" style={"background-color: " <> hd(@types).color}></span>{hd(@types).label}</p>
        {/if}
      </div>
      {%for r <- @results}
        {%if r.id in @picked}
          <div class="picked mt-4 rounded-box border border-base-300 p-3">
            <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
              <span class="result-score text-2xl font-semibold tabular-nums">{r.score}</span>
              {%if r.recorded}<span class="text-sm text-base-content/70">Edited · recorded {r.recorded}</span>{/if}
              <span class="text-sm">{r.date}</span>
              <button class="ml-auto btn btn-xs btn-ghost" $click={:close, id: r.id}>Close</button>
            </div>
            <p class="mt-1 flex items-center gap-1.5 text-sm text-base-content/70"><span class="inline-block size-2.5 shrink-0 rounded-full" style={"background-color: " <> r.color}></span>{r.test}</p>
            <p class="text-sm">{r.facts}</p>
            {%if r.note}<p class="mt-1 whitespace-pre-wrap text-sm italic">{r.note}</p>{/if}
          </div>
        {/if}
      {/for}
    {/if}
    """
  end

  # The From and To boxes, one pill beside the chips, lit like a chip while they set the dates.
  def dates_class(on) do
    base =
      "inline-flex h-7 items-center gap-1.5 rounded-full border px-3 text-xs transition-colors"

    if on,
      do: base <> " border-primary bg-primary/10",
      else: base <> " border-base-300 hover:border-base-content/40"
  end

  # Whether a result of the dot is one of those shown under the chart.
  def picked?(dot, picked), do: Enum.any?(dot.ids, &(&1 in picked))

  def count_text(1), do: "1 result"
  def count_text(n), do: "#{n} results"

  # A chip of the test type filter.
  def action(:filter, %{key: key}, component) do
    keys = Enum.map(component.state.types, & &1.key)
    filter = ResultsFilter.tap(component.state.filter, key, keys)

    component
    |> put_state(:filter, filter)
    |> redraw()
  end

  def action(:metric, %{metric: metric}, component) do
    component
    |> put_state(:metric, metric)
    |> redraw()
  end

  def action(:range, %{range: range}, component) do
    component
    |> put_state(:range, range)
    |> redraw()
  end

  # A date typed or picked in From or To: the dates are those boxes' from then on.
  def action(:date, %{which: which, event: %{value: value}}, component) do
    component
    |> put_state(which, if(value == "", do: nil, else: value))
    |> put_state(:range, "custom")
    |> redraw()
  end

  def action(:pick, %{ids: ids}, component), do: put_state(component, :picked, ids)

  def action(:close, %{id: id}, component),
    do: put_state(component, :picked, List.delete(component.state.picked, id))

  # A phone synced, or a result was deleted.
  def action(:results_changed, _params, component), do: redraw(component)

  def action(:drawn, %{seq: seq} = params, component) do
    # Only the last one asked for (clicks quicker than the server answers).
    if seq == component.state.seq do
      ids = Enum.flat_map(params.chart.dots, & &1.ids)

      component
      |> put_state(:results, params.results)
      |> put_state(:types, params.types)
      |> put_state(:filter, params.filter)
      |> put_state(:chart, params.chart)
      |> put_state(:from, params.chart.from)
      |> put_state(:to, params.chart.to)
      |> put_state(:picked, Enum.filter(component.state.picked, &(&1 in ids)))
    else
      component
    end
  end

  defp redraw(component) do
    s = component.state
    seq = s.seq + 1

    component
    |> put_state(:seq, seq)
    |> put_command(:draw,
      seq: seq,
      filter: s.filter,
      metric: s.metric,
      range: s.range,
      from: s.from,
      to: s.to
    )
  end

  def command(:draw, params, server) do
    user = get_stash(server, :current_user)
    list = Results.list(user.id)
    {results, types} = ResultsPage.load(list)
    metric = metric(params.metric)
    filter = ResultsFilter.keep(params.filter, Enum.map(types, & &1.key))
    range = if params.range in range_keys(), do: params.range, else: "all"
    chart = chart(user.id, list, filter, {range, params.from, params.to}, metric)

    server
    |> ResultsPage.keep_filter(filter)
    |> put_session(:graph_metric, metric)
    |> put_session(:graph_dates, %{"range" => range, "from" => params.from, "to" => params.to})
    |> put_action(:drawn,
      seq: params.seq,
      results: results,
      types: types,
      filter: filter,
      chart: chart
    )
  end

  defp chart(user_id, list, filter, {range, from, to}, metric) do
    window = Graph.window(range, from, to, System.os_time(:second))
    # (Read from the logs, so only when it's asked for.)
    hard = if metric == "hard", do: Results.hard_averages(user_id, list), else: %{}

    list
    |> Graph.build(filter, window,
      metric: metric,
      hard: hard,
      max_hr: Accounts.max_heart_rate(user_id)
    )
    |> Map.merge(%{unit: Graph.unit(metric), none: none_text(metric, filter)})
  end

  defp none_text("level", [key]) do
    if TestType.intervals_key?(key),
      do: "Interval training has no level. Pick another view.",
      else: "No results in these dates."
  end

  defp none_text(metric, _filter) when metric in ["level", "levels", "time"],
    do: "No results in these dates."

  defp none_text(_metric, _filter), do: "No heart rates in these dates."
end
