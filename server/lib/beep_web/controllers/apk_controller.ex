defmodule BeepWeb.ApkController do
  @moduledoc """
  A phone app version's APK to download, and uploading one (`Beep.Apks`), for the Apps page.
  Only for the server's first account, from this machine or its local network, as the page.
  """

  use BeepWeb, :controller

  alias Beep.Apks

  def download(conn, %{"id" => id}) do
    with :ok <- allowed(conn),
         path when is_binary(path) <- Apks.apk_path(id) do
      conn
      |> put_resp_content_type("application/vnd.android.package-archive")
      |> put_resp_header("content-disposition", ~s(attachment; filename="beep-#{id}.apk"))
      |> send_file(200, path)
    else
      _ -> conn |> put_status(404) |> text("Not found")
    end
  end

  def upload(conn, %{"apk" => %Plug.Upload{path: path}} = params) do
    case allowed(conn) do
      :ok -> keep(conn, path, params["note"])
      :error -> conn |> put_status(404) |> text("Not found")
    end
  end

  def upload(conn, _params) do
    conn
    |> put_flash(:error, "Choose an APK to upload first.")
    |> redirect(to: "/apps")
  end

  defp keep(conn, path, note) do
    meta =
      case Apks.badging(path) do
        {:ok, %{package: package} = b} ->
          if package == Beep.Apps.android_package(),
            do: {:ok, %{code: b.code, name: b.name}},
            else: {:error, "That APK is #{package}, not Beep Test."}

        # No aapt2 here: kept without its version.
        {:error, _} ->
          {:ok, %{}}
      end

    with {:ok, meta} <- meta,
         true <- zip?(path) || {:error, "That isn't an APK."},
         {:ok, version} <-
           Apks.add(
             path,
             Map.merge(meta, %{source: "upload", subject: blank_nil(note)})
           ) do
      conn
      |> put_flash(:info, "Uploaded: #{BeepWeb.AppsPage.version_label(version)}.")
      |> redirect(to: "/apps")
    else
      {:error, message} when is_binary(message) ->
        conn |> put_flash(:error, message) |> redirect(to: "/apps")

      _ ->
        conn |> put_flash(:error, "That upload couldn't be kept.") |> redirect(to: "/apps")
    end
  end

  # An APK is a zip file.
  defp zip?(path) do
    case File.open(path, [:read, :binary], &IO.binread(&1, 4)) do
      {:ok, "PK" <> <<3, 4>>} -> true
      _ -> false
    end
  end

  defp blank_nil(nil), do: nil

  defp blank_nil(s) do
    case String.trim(s) do
      "" -> nil
      s -> String.slice(s, 0, 100)
    end
  end

  defp allowed(conn) do
    user = conn.assigns.current_scope && conn.assigns.current_scope.user

    if user && Beep.Accounts.first_user?(user) && BeepWeb.LocalOnly.local_request?(conn),
      do: :ok,
      else: :error
  end
end
