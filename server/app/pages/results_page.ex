defmodule BeepWeb.ResultsPage do
  @moduledoc """
  Your Beep Test results, as your phones synced them (`Beep.Results`), newest first: the score
  (an edited one with the recorded one beside it), the date, course and speeds, distance, time,
  heart rate and the note. Delete removes one here and, at their next sync, on your phones and
  the watch. The list follows the phones' syncs without a reload (`Beep.Results.channel/1`).
  """

  use Hologram.Page

  alias Beep.Results

  route("/")

  layout(BeepWeb.MainLayout, page_title: "Results")

  middleware(BeepWeb.RequireUser)

  def init(_params, component, server) do
    user = get_stash(server, :current_user)

    component =
      component
      |> put_state(:results, rows(user.id))
      |> put_state(:confirm, nil)
      |> put_state(:flash, get_stash(server, :flash))

    {component, put_subscription(server, Results.channel(user.id))}
  end

  def template do
    ~HOLO"""
    <h1 class="text-2xl font-semibold">Results</h1>
    {%if @flash["info"]}<p id="flash-info" class="alert alert-info mt-4">{@flash["info"]}</p>{/if}
    {%if @results == []}
      <div id="no-results" class="mt-6 rounded-box border border-base-300 p-4">
        <p>No results yet.</p>
        <p class="mt-2 text-sm text-base-content/70">Sign the Beep Test app in to this server (<a href="/devices" class="link">Phones</a> has a code to type on the phone), and the results on the phone come here, and stay in step from then on.</p>
      </div>
    {%else}
      <ul id="results" class="mt-6 divide-y divide-base-300">
        {%for r <- @results}
          <li class="result py-3" id={"result-" <> r.id}>
            <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
              <span class="result-score text-2xl font-semibold tabular-nums">{r.score}</span>
              {%if r.recorded}<span class="result-recorded text-sm text-base-content/70">Edited · recorded {r.recorded}</span>{/if}
              <span class="result-date text-sm">{r.date}</span>
              <span class="ml-auto"></span>
              {%if @confirm == r.id}
                <button class="result-delete-confirm btn btn-xs btn-error" $click={command: :delete, params: %{id: r.id}}>Delete</button>
                <button class="btn btn-xs" $click={:confirm, id: nil}>Cancel</button>
              {%else}
                <button class="result-delete btn btn-xs btn-ghost" $click={:confirm, id: r.id}>Delete</button>
              {/if}
            </div>
            <p class="result-test mt-1 text-sm text-base-content/70">{r.test}</p>
            <p class="result-facts text-sm">{r.facts}</p>
            {%if r.note}<p class="result-note mt-1 whitespace-pre-wrap text-sm italic">{r.note}</p>{/if}
          </li>
        {/for}
      </ul>
    {/if}
    """
  end

  def action(:confirm, %{id: id}, component), do: put_state(component, :confirm, id)

  # A phone synced, or a result was deleted here or in another tab.
  def action(:results_changed, _params, component), do: put_command(component, :refresh)

  def action(:refreshed, %{results: results}, component) do
    ids = Enum.map(results, & &1.id)

    component
    |> put_state(:results, results)
    |> put_state(:confirm, if(component.state.confirm in ids, do: component.state.confirm))
  end

  def command(:delete, %{id: id}, server) do
    user = get_stash(server, :current_user)
    _ = Results.delete(user.id, id)
    put_action(server, :refreshed, results: rows(user.id))
  end

  def command(:refresh, _params, server) do
    put_action(server, :refreshed, results: rows(get_stash(server, :current_user).id))
  end

  # Plain maps of text: the page's state goes to the browser.
  defp rows(user_id) do
    for r <- Results.list(user_id) do
      %{
        id: r.id,
        score: r.score,
        recorded: r.recorded,
        date: date(r.at),
        test: test(r),
        facts: facts(r),
        note: r.note
      }
    end
  end

  @doc false
  def test(r) do
    [
      if(r.treadmill, do: "Treadmill", else: r.course && "#{r.course} m"),
      r.speeds,
      r.on_phone && "on the phone alone",
      r.late && "Auto stop: #{r.late} late"
    ]
    |> Enum.filter(& &1)
    |> Enum.join(" · ")
  end

  @doc false
  def facts(r) do
    [
      r.distance && "#{r.distance} m",
      r.duration && duration(r.duration),
      r.avg && "avg #{r.avg} bpm",
      r.max && "max #{r.max} bpm"
    ]
    |> Enum.filter(& &1)
    |> Enum.join(" · ")
  end

  @doc false
  def duration(s),
    do: "#{div(s, 60)}:#{s |> rem(60) |> Integer.to_string() |> String.pad_leading(2, "0")}"

  # In this computer's time zone (the server runs on it): "Tue 16 Dec 2026, 09:30".
  defp date(%DateTime{} = at) do
    {{y, mo, d} = day, {h, mi, _}} =
      at |> DateTime.to_unix() |> :calendar.system_time_to_local_time(:second)

    weekday = Enum.at(~w(Mon Tue Wed Thu Fri Sat Sun), :calendar.day_of_the_week(day) - 1)
    month = Enum.at(~w(Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec), mo - 1)
    "#{weekday} #{d} #{month} #{y}, #{pad(h)}:#{pad(mi)}"
  end

  @doc false
  # "16 Dec 2026", in this computer's time zone.
  def short_date(%DateTime{} = at) do
    {{y, mo, d}, _} = at |> DateTime.to_unix() |> :calendar.system_time_to_local_time(:second)
    "#{d} #{Enum.at(~w(Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec), mo - 1)} #{y}"
  end

  defp pad(n), do: n |> Integer.to_string() |> String.pad_leading(2, "0")
end
