defmodule BeepWeb.HeartPage do
  @moduledoc """
  Heart rate: your results' heart rate over each test, one line a result in one chart
  (`BeepWeb.HeartChart`), so a test can be held up against the ones before it. The newest is
  the solid line, and each older one is fainter. Chips pick how many of the newest to show and
  the test type; another option puts the low-confidence readings back (the phone leaves them out
  too). Picking a result in the key under the chart brings its line forward. The chart follows
  the phones' syncs without a reload (`Beep.Results.channel/1`).
  """

  use Hologram.Page

  alias Beep.Results
  alias BeepWeb.HeartChart

  route("/heart")

  layout(BeepWeb.MainLayout, page_title: "Heart rate")

  middleware(BeepWeb.RequireUser)

  def init(_params, component, server) do
    user = get_stash(server, :current_user)
    count = HeartChart.default_count()

    component =
      component
      |> put_state(:count, count)
      |> put_state(:type, nil)
      |> put_state(:low, false)
      |> put_state(:focus, nil)
      |> put_state(:counts, HeartChart.counts())
      |> put_state(:chart, chart(user.id, count, nil, false))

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
      <div id="heart-filters" class="mt-4 flex flex-wrap items-center gap-2">
        <span class="text-sm text-base-content/70">Show</span>
        {%for n <- @counts}
          <button class={chip_class(n == @count)} id={"heart-count-" <> Integer.to_string(n)} $click={:count, n: n}>{count_label(n)}</button>
        {/for}
      </div>
      {%if length(@chart.types) > 1}
        <div id="heart-types" class="mt-2 flex flex-wrap items-center gap-2">
          <span class="text-sm text-base-content/70">Test</span>
          <button class={chip_class(@chart.type == nil)} id="heart-type-all" $click={:type, key: nil}>All</button>
          {%for t <- @chart.types}
            <button class={chip_class(@chart.type == t.key)} $click={:type, key: t.key}>{t.label}</button>
          {/for}
        </div>
      {/if}
      <div class="mt-4 rounded-box border border-base-300 p-2 sm:p-3">
        <svg id="heart-chart" viewBox={"0 0 #{@chart.w} #{@chart.h}"} class="block h-auto w-full text-base-content" role="img" aria-label="Heart rate over each test, bpm against minutes">
          {%for tick <- @chart.y_ticks}
            <line x1={@chart.plot.x} x2={@chart.plot.x + @chart.plot.w} y1={tick.y} y2={tick.y} stroke="currentColor" stroke-opacity="0.12" />
            <text x={@chart.plot.x - 6} y={tick.y} dy="0.32em" text-anchor="end" font-size="11" fill="currentColor" fill-opacity="0.6">{tick.label}</text>
          {/for}
          {%for tick <- @chart.x_ticks}
            <line x1={tick.x} x2={tick.x} y1={@chart.plot.y} y2={@chart.plot.bottom} stroke="currentColor" stroke-opacity="0.06" />
            <text x={tick.x} y={@chart.plot.bottom + 16} text-anchor="middle" font-size="11" fill="currentColor" fill-opacity="0.6">{tick.label}</text>
          {/for}
          <text x={@chart.plot.x + @chart.plot.w / 2} y={@chart.plot.bottom + 34} text-anchor="middle" font-size="11" fill="currentColor" fill-opacity="0.6">minutes from the start</text>
          <text x={@chart.plot.x - 6} y={@chart.plot.y - 2} text-anchor="end" font-size="11" fill="currentColor" fill-opacity="0.6">bpm</text>
          {%for line <- @chart.lines}
            <path class={"heart-line text-rose-500" <> if(line.newest, do: " heart-newest", else: "")} id={"heart-line-" <> line.id} d={line.d} fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width={line_width(line, @focus)} stroke-opacity={line_opacity(line, @focus)}><title>{line.score} · {line.date}</title></path>
          {/for}
          {%for line <- @chart.lines}
            {%if line.id == @focus}
              <path d={line.d} fill="none" stroke="currentColor" class="text-rose-500" stroke-linejoin="round" stroke-linecap="round" stroke-width="3"></path>
            {/if}
          {/for}
        </svg>
      </div>
      <ul id="heart-key" class="mt-3 divide-y divide-base-300">
        {%for line <- @chart.shown}
          <li>
            <button class={key_class(line.id == @focus)} id={"heart-key-" <> line.id} $click={:focus, id: line.id}>
              <svg viewBox="0 0 28 8" class="h-2 w-7 shrink-0 text-rose-500"><line x1="1" y1="4" x2="27" y2="4" stroke="currentColor" stroke-linecap="round" stroke-width={line.width} stroke-opacity={line.opacity} /></svg>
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

  def action(:count, %{n: n}, component) do
    component |> put_state(:count, n) |> rechart()
  end

  def action(:type, %{key: key}, component) do
    component |> put_state(:type, key) |> put_state(:focus, nil) |> rechart()
  end

  def action(:low, _params, component) do
    component |> put_state(:low, !component.state.low) |> rechart()
  end

  def action(:focus, %{id: id}, component) do
    put_state(component, :focus, if(component.state.focus == id, do: nil, else: id))
  end

  # A phone synced, or a result was deleted.
  def action(:results_changed, _params, component), do: rechart(component)

  def action(:charted, %{chart: chart}, component) do
    ids = Enum.map(chart.shown, & &1.id)

    component
    |> put_state(:chart, chart)
    |> put_state(:focus, if(component.state.focus in ids, do: component.state.focus))
  end

  def command(:chart, %{count: count, type: type, low: low}, server) do
    user = get_stash(server, :current_user)
    put_action(server, :charted, chart: chart(user.id, count, type, low))
  end

  defp rechart(component) do
    %{count: count, type: type, low: low} = component.state
    put_command(component, :chart, count: count, type: type, low: low)
  end

  defp chart(user_id, count, type, low) do
    user_id
    |> Results.with_logs()
    |> HeartChart.build(count: count, type: type, low: low)
  end

  def chip_class(true), do: "btn btn-xs btn-primary"
  def chip_class(false), do: "btn btn-xs btn-ghost border border-base-300"

  def key_class(true),
    do: "flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-2 py-2 text-left bg-base-content/8"

  def key_class(false),
    do:
      "flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-2 py-2 text-left hover:bg-base-content/5"

  def count_label(0), do: "All"
  def count_label(n), do: "Last #{n}"

  # A line picked in the key is drawn again on top (in the template), so here it's only hidden
  # behind that; the others step back while one is picked.
  def line_opacity(line, nil), do: line.opacity
  def line_opacity(%{id: id}, id), do: "0"
  def line_opacity(line, _focus), do: line.dim

  def line_width(line, _focus), do: line.width

  def without_text(1), do: "1 result has no heart rate."
  def without_text(n), do: "#{n} results have no heart rate."
end
