defmodule BeepWeb.HeartPage do
  @moduledoc """
  Heart rate: your results' heart rate over each test, one line a result in one chart
  (`BeepWeb.HeartChart`), so a test can be held up against the ones before it. The newest is
  the solid line, and each older one is fainter. A slider and a box pick how many of the newest
  to show, and the test type filter (`BeepWeb.ResultsFilter`, its picks shared with Results and
  Graph) which types; another option puts the low-confidence readings back (the phone leaves them
  out too). The Levels toggle draws each test by level instead of by time, every level the same
  width, so tests with different timings line up level by level. A dotted line marks where each heart rate
  zone begins, from the maximum heart rate in the phone app's Settings, which the phone says as it
  syncs (`Beep.Accounts.max_heart_rate/1`). Picking a result in the key under the chart brings its line forward. The chart follows
  the phones' syncs without a reload (`Beep.Results.channel/1`).
  """

  use Hologram.Page

  alias Beep.Accounts
  alias Beep.Results
  alias BeepWeb.HeartChart
  alias BeepWeb.ResultsFilter
  alias BeepWeb.ResultsPage

  route("/heart")

  layout(BeepWeb.MainLayout, page_title: "Heart rate")

  middleware(BeepWeb.RequireUser)

  state(:want, :any)
  state(:count_text, :string)
  state(:low, :boolean)
  state(:by_level, :boolean)
  state(:focus, :any)
  state(:seq, :integer)
  state(:chart, :map)

  def init(_params, component, server) do
    user = get_stash(server, :current_user)
    filter = get_session(server, :results_filter) || []
    want = get_session(server, :heart_count)
    by_level = get_session(server, :heart_by_level) == true
    chart = chart(user.id, want, filter, false, by_level)

    component =
      component
      # The number last asked for, kept while a filter has fewer.
      |> put_state(:want, want)
      |> put_state(:count_text, Integer.to_string(chart.count))
      |> put_state(:low, false)
      |> put_state(:by_level, by_level)
      |> put_state(:focus, nil)
      |> put_state(:seq, 0)
      |> put_state(:chart, chart)

    {component, put_subscription(server, Results.channel(user.id))}
  end

  def template do
    ~HOLO"""
    <h1 class="text-2xl font-semibold">Heart rate</h1>
    {%if @chart.types == []}
      <div id="no-heart" class="mt-6 rounded-box border border-base-300 p-4">
        <p>No heart rate yet.</p>
        <p class="mt-2 text-sm text-base-content/70">A test run with the watch keeps its heart rate, and it comes here with the result once the phone has it from the watch and has synced.</p>
      </div>
    {%else}
      <p class="mt-1 text-sm text-base-content/70">Each test's heart rate from its start. The newest is the solid line; older ones are fainter.</p>
      <div class="mt-4"><ResultsFilter types={@chart.types} filter={@chart.filter} /></div>
      <div id="heart-count" class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        <span class="text-base-content/70">Last</span>
        {%if @chart.total > 1}
          <input id="heart-count-slider" type="range" class="range range-xs range-primary w-48 sm:w-64" min="1" max={@chart.total} step="1" value={@chart.count} $change={:count, typed: false} />
        {/if}
        <input id="heart-count-box" type="number" class="input input-xs w-16 tabular-nums" min="1" max={@chart.total} step="1" value={@count_text} $change={:count, typed: true} />
        <span class="text-base-content/70">of {@chart.total} {if @chart.total == 1 do "test" else "tests" end}</span>
        <label class="ml-auto flex cursor-pointer items-center gap-2">
          <input type="checkbox" id="heart-levels" class="toggle toggle-sm toggle-primary" checked={@by_level} $change="by_level" />
          Levels
        </label>
      </div>
      <div class="mt-4 rounded-box border border-base-300 p-2 sm:p-3">
        <svg id="heart-chart" viewBox={"0 0 #{@chart.w} #{@chart.h}"} class="block h-auto w-full text-base-content" role="img" aria-label="Heart rate over each test, bpm against minutes">
          {%for band <- @chart.bands}
            <rect class="heart-band" x={band.x} y={@chart.plot.y} width={band.w} height={@chart.plot.h} fill="currentColor" fill-opacity="0.045" />
          {/for}
          {%for tick <- @chart.y_ticks}
            {%if @chart.zones == []}
              <line x1={@chart.plot.x} x2={@chart.plot.x + @chart.plot.w} y1={tick.y} y2={tick.y} stroke="currentColor" stroke-opacity="0.12" />
            {/if}
            <text x={@chart.plot.x - 6} y={tick.y} dy="0.32em" text-anchor="end" font-size="11" fill="currentColor" fill-opacity="0.6">{tick.label}</text>
          {/for}
          {%for zone <- @chart.zones}
            <g class={"heart-zone " <> zone_class(zone.zone)} id={"heart-zone-#{zone.zone}"}>
              <line x1={@chart.plot.x} x2={@chart.plot.x + @chart.plot.w} y1={zone.y} y2={zone.y} stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="0 4" />
              <text x={@chart.plot.x - 6} y={zone.y} dy="0.32em" text-anchor="end" font-size="11" fill="currentColor">{zone.bpm}</text>
              <text x={@chart.plot.x + @chart.plot.w + 6} y={zone.y} dy="0.32em" font-size="11" fill="currentColor">{zone.name}</text>
            </g>
          {/for}
          {%for tick <- @chart.x_ticks}
            {%if !@chart.by_level}
              <line x1={tick.x} x2={tick.x} y1={@chart.plot.y} y2={@chart.plot.bottom} stroke="currentColor" stroke-opacity="0.06" />
            {/if}
            <text x={tick.x} y={@chart.plot.bottom + 16} text-anchor="middle" font-size="11" fill="currentColor" fill-opacity="0.6">{tick.label}</text>
          {/for}
          <text x={@chart.plot.x + @chart.plot.w / 2} y={@chart.plot.bottom + 34} text-anchor="middle" font-size="11" fill="currentColor" fill-opacity="0.6">{@chart.x_label}</text>
          <text x={@chart.plot.x - 6} y={@chart.plot.y - 2} text-anchor="end" font-size="11" fill="currentColor" fill-opacity="0.6">bpm</text>
          {%for line <- @chart.lines}
            <path class={"heart-line" <> if(line.newest, do: " heart-newest", else: "")} id={"heart-line-" <> line.id} d={line.d} fill="none" stroke={line.color} stroke-linejoin="round" stroke-linecap="round" stroke-width={line_width(line, @focus)} stroke-opacity={line_opacity(line, @focus)}><title>{line.score} · {line.date}</title></path>
          {/for}
          {%for line <- @chart.lines}
            {%if line.id == @focus}
              <path d={line.d} fill="none" stroke={line.color} stroke-linejoin="round" stroke-linecap="round" stroke-width="3"></path>
            {/if}
          {/for}
        </svg>
      </div>
      {%if @chart.zones != []}
        <p id="heart-zones" class="mt-2 text-sm text-base-content/70">The dotted lines are where each heart rate zone begins, from the maximum heart rate in the phone app's Settings.</p>
      {/if}
      <ul id="heart-key" class="mt-3 divide-y divide-base-300">
        {%for line <- @chart.shown}
          <li>
            <button class={key_class(line.id == @focus)} id={"heart-key-" <> line.id} $click={:focus, id: line.id}>
              <svg viewBox="0 0 28 8" class="h-2 w-7 shrink-0"><line x1="1" y1="4" x2="27" y2="4" stroke={line.color} stroke-linecap="round" stroke-width={line.width} stroke-opacity={line.opacity} /></svg>
              <span class="w-12 text-lg font-semibold tabular-nums">{line.score}</span>
              <span class="text-sm">{line.date}</span>
              <span class="text-sm text-base-content/70">{line.test}</span>
              <span class="ml-auto text-sm text-base-content/70 tabular-nums">{line.facts}</span>
            </button>
          </li>
        {/for}
      </ul>
      <div class="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 text-sm text-base-content/70">
        <label class="flex cursor-pointer items-center gap-2">
          <input type="checkbox" id="heart-low" class="checkbox checkbox-sm" checked={@low} $change="low" />
          Show readings under 50% confidence
        </label>
        {%if @chart.without > 0}
          <span id="heart-without">{without_text(@chart.without)}</span>
        {/if}
      </div>
    {/if}
    """
  end

  # The slider moved, or a number typed in the box (left as typed while it isn't one).
  def action(:count, %{typed: typed, event: %{value: value}}, component) do
    component
    |> put_state(:count_text, if(typed, do: value, else: component.state.count_text))
    |> rechart(count: value, typed: typed)
  end

  # A chip of the test type filter.
  def action(:filter, %{key: key}, component) do
    chart = component.state.chart
    filter = ResultsFilter.tap(chart.filter, key, Enum.map(chart.types, & &1.key))

    component
    |> put_state(:focus, nil)
    |> rechart(filter: filter)
  end

  def action(:by_level, _params, component) do
    component |> put_state(:by_level, !component.state.by_level) |> rechart([])
  end

  def action(:low, _params, component) do
    component |> put_state(:low, !component.state.low) |> rechart([])
  end

  def action(:focus, %{id: id}, component) do
    put_state(component, :focus, if(component.state.focus == id, do: nil, else: id))
  end

  # A phone synced, or a result was deleted.
  def action(:results_changed, _params, component), do: rechart(component, [])

  def action(:charted, %{seq: seq, chart: chart, want: want, typed: typed}, component) do
    # Only the last one asked for (a slider dragged quicker than the server answers).
    if seq == component.state.seq do
      ids = Enum.map(chart.shown, & &1.id)

      component
      |> put_state(:chart, chart)
      |> put_state(:want, want)
      |> put_state(:focus, if(component.state.focus in ids, do: component.state.focus))
      |> put_state(
        :count_text,
        if(typed, do: component.state.count_text, else: Integer.to_string(chart.count))
      )
    else
      component
    end
  end

  def command(:chart, params, server) do
    user = get_stash(server, :current_user)
    count = whole(params.count)
    want = count || params.want
    chart = chart(user.id, want, params.filter, params.low, params.by_level)

    server
    |> ResultsPage.keep_filter(chart.filter)
    |> put_session(:heart_count, want)
    |> put_session(:heart_by_level, params.by_level)
    |> put_action(:charted,
      seq: params.seq,
      chart: chart,
      want: want,
      # Typed text stays as it is while it isn't a number yet, or is the number shown; else
      # the box shows the count.
      typed: params.typed and count in [nil, chart.count]
    )
  end

  # The chart again, with `changes` (`:count`, the slider's or box's text, and `:typed`, which
  # it was; `:filter`).
  defp rechart(component, changes) do
    s = component.state
    seq = s.seq + 1

    component
    |> put_state(:seq, seq)
    |> put_command(:chart,
      seq: seq,
      count: Keyword.get(changes, :count),
      typed: Keyword.get(changes, :typed, false),
      want: s.want,
      filter: Keyword.get(changes, :filter, s.chart.filter),
      low: s.low,
      by_level: s.by_level
    )
  end

  defp chart(user_id, count, filter, low, by_level) do
    # By all the results, with heart rate or not, so a type is the colour it is on the Graph.
    colors = user_id |> Results.list() |> Results.colors()

    user_id
    |> Results.with_logs()
    |> HeartChart.build(
      count: count,
      filter: filter,
      low: low,
      by_level: by_level,
      colors: colors,
      max_hr: Accounts.max_heart_rate(user_id)
    )
  end

  defp whole(n) when is_integer(n), do: n

  defp whole(text) when is_binary(text) do
    case Integer.parse(String.trim(text)) do
      {n, ""} when n >= 1 -> n
      _ -> nil
    end
  end

  defp whole(_), do: nil

  # The zones' colours, the phone's (ui/heart.rs, zone_color), green and amber dark enough to read on
  # a light page. These pages follow the system's theme, not data-theme, so `dark:` doesn't do it.
  def zone_class(1), do: "text-[#7a8aa6]"
  def zone_class(2), do: "text-[#4f7cff]"
  def zone_class(3), do: "text-[#1a7338] [@media(prefers-color-scheme:dark)]:text-[#2eb85c]"
  def zone_class(4), do: "text-[#8a5a00] [@media(prefers-color-scheme:dark)]:text-[#f0a820]"
  def zone_class(_), do: "text-[#e04a4a]"

  def key_class(true),
    do: "flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-2 py-2 text-left bg-base-content/8"

  def key_class(false),
    do:
      "flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-2 py-2 text-left hover:bg-base-content/5"

  # A line picked in the key is drawn again on top (in the template), so here it's only hidden
  # behind that; the others step back while one is picked.
  def line_opacity(line, nil), do: line.opacity
  def line_opacity(%{id: id}, id), do: "0"
  def line_opacity(line, _focus), do: line.dim

  def line_width(line, _focus), do: line.width

  def without_text(1), do: "1 result has no heart rate."
  def without_text(n), do: "#{n} results have no heart rate."
end
