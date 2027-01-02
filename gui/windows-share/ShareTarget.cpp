// The Windows share contract requires a windowsApp activation. Keep this
// entry point in the same AppContainer as the packaged Tauri application.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <winrt/Windows.ApplicationModel.Activation.h>
#include <winrt/Windows.ApplicationModel.Core.h>
#include <winrt/Windows.ApplicationModel.DataTransfer.ShareTarget.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Security.Cryptography.h>
#include <winrt/Windows.Storage.AccessCache.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.UI.Core.h>
#include <chrono>
#include <vector>

using namespace winrt;
using namespace Windows::ApplicationModel;
using namespace Windows::ApplicationModel::Activation;
using namespace Windows::ApplicationModel::Core;
using namespace Windows::Storage::AccessCache;
using namespace Windows::UI::Core;
using Windows::Security::Cryptography::CryptographicBuffer;

// Match platform/windows/share.rs. No path, command line or network data
// crosses the boundary. The main app consumes only complete grant batches.
static fire_and_forget accept_share(DataTransfer::ShareTarget::ShareOperation operation) {
    StorageItemAccessList list{nullptr};
    std::vector<hstring> tokens;
    try {
        operation.ReportStarted();
        auto items = co_await operation.Data().GetStorageItemsAsync();
        auto count = items.Size();
        if (!count || count > 1000) throw hresult_invalid_argument();

        auto package = Package::Current();
        auto apps = co_await package.GetAppListEntriesAsync();
        auto id = package.Id().FamilyName() + L"!Hermod";
        AppListEntry main{nullptr};
        for (auto const& app : apps) {
            if (app.AppUserModelId() == id) main = app;
        }
        if (!main) throw hresult_error(E_FAIL);

        apartment_context ui;
        co_await resume_background();
        list = StorageApplicationPermissions::FutureAccessList();
        auto nonce = CryptographicBuffer::EncodeToHexString(CryptographicBuffer::GenerateRandom(8));
        auto now = std::chrono::system_clock::to_time_t(std::chrono::system_clock::now());
        auto prefix = L"hermod-share-v1/" + to_hstring(now) + L"/" + nonce + L"/" + to_hstring(count) + L"/";
        tokens.reserve(count);
        for (uint32_t index = 0; index < count; ++index) {
            tokens.push_back(list.Add(items.GetAt(index), prefix + to_hstring(index)));
        }
        co_await ui;
        operation.ReportDataRetrieved();
        if (!(co_await main.LaunchAsync())) throw hresult_error(E_FAIL);
        tokens.clear(); // The draft owns the grants even if the source closes.
        operation.ReportCompleted();
    } catch (...) {
        for (auto const& token : tokens) {
            try { list.Remove(token); } catch (...) {}
        }
        try { operation.ReportError(L"Hermod could not import these files. Try the file picker."); }
        catch (...) {} // The share sheet may already have closed.
    }
}

struct ShareView : implements<ShareView, IFrameworkView> {
    void Initialize(CoreApplicationView const& view) {
        view.Activated([](auto const&, IActivatedEventArgs const& args) {
            auto share = args.try_as<ShareTargetActivatedEventArgs>();
            if (!share) {
                CoreApplication::Exit();
                return;
            }
            CoreWindow::GetForCurrentThread().Activate();
            accept_share(share.ShareOperation());
        });
    }
    void SetWindow(CoreWindow const&) {}
    void Load(hstring const&) {}
    void Run() {
        CoreWindow::GetForCurrentThread().Dispatcher().ProcessEvents(CoreProcessEventsOption::ProcessUntilQuit);
    }
    void Uninitialize() {}
};

struct ShareSource : implements<ShareSource, IFrameworkViewSource> {
    IFrameworkView CreateView() { return make<ShareView>(); }
};

int __stdcall wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    init_apartment();
    CoreApplication::Run(make<ShareSource>());
    return 0;
}
