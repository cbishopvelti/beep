defmodule BeepWeb.ConfirmModal do
  @moduledoc """
  "Are you sure?" before a 🗑 or a delete: a pop-up with the question, a line on what happens,
  Cancel and the action's button (red). The page shows it while it has something to ask
  (`@confirming`), and gets `:confirm_cancel` (Cancel, Escape's backdrop click) or `:confirm_go`
  back as its own actions, or `target`'s:

      {%if @confirming}
        <ConfirmModal title={@confirming.title} text={@confirming.text} go={@confirming.go} />
      {/if}
  """

  use Hologram.Component

  prop(:title, :string, required: true)
  prop(:text, :string, default: "")
  prop(:go, :string, default: "Archive")
  # Whose actions the buttons send: the page's, or a component's cid.
  prop(:target, :string, default: "page")

  def template do
    ~HOLO"""
    <div id="confirm" class="modal modal-open z-[1100]">
      <div class="modal-box max-w-sm">
        <h3 id="confirm-title" class="text-lg font-semibold">{@title}</h3>
        {%if @text != ""}<p id="confirm-text" class="mt-2 text-sm text-base-content/70">{@text}</p>{/if}
        <div class="modal-action">
          <button type="button" id="confirm-cancel" class="btn btn-ghost btn-sm" $click={action: :confirm_cancel, target: @target}>Cancel</button>
          <button type="button" id="confirm-go" class="btn btn-error btn-sm" $click={action: :confirm_go, target: @target}>{@go}</button>
        </div>
      </div>
      <div class="modal-backdrop" $click={action: :confirm_cancel, target: @target}></div>
    </div>
    """
  end
end
