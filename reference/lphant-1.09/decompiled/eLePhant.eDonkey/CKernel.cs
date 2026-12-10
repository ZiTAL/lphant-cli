using System;
using System.Collections;
using System.Collections.Specialized;
using System.Globalization;
using System.IO;
using System.Net;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using eLePhant.Classes;
using eLePhant.TelnetInterface;
using eLePhant.Types;
using eLePhant.WebInterface;

namespace eLePhant.eDonkey;

public class CKernel
{
	public const string CONFIG_FILE = "config.xml";

	internal static Config Preferences;

	internal static Globalization Globalization;

	internal static CListener Listener;

	internal static CConnectionsList ConnectionsList;

	internal static CServersList ServersList;

	internal static CFilesList FilesList;

	internal static CClientsList ClientsList;

	internal static CFriendsList FriendsList;

	public static CInterfaceGateway[] InterfaceGateway = new CInterfaceGateway[5];

	internal static CQueue Queue;

	internal static SortedList Searchs;

	internal static int LastSearch;

	internal static CUDPListener UDPListener;

	internal static CRemoting Sremoto;

	internal static CStatistics GlobalStatistics;

	internal static ChttpDownload httpDownload;

	internal static CIPFilter IPFilter;

	internal static CSourcesOld SourcesOld;

	internal static CWebCache WebCache;

	internal static CWebServer WebServer;

	internal static CTelnetSession LocalTelnetSession;

	internal static CTelnetListener TelnetListener;

	internal static CCategoriesList CategoriesList;

	private static bool m_PortChanged;

	private static string m_Version;

	internal static string LastLogMessage;

	public static string Version => m_Version;

	public static string DllDirectory
	{
		get
		{
			string location = Assembly.GetExecutingAssembly().Location;
			return Path.GetDirectoryName(location) + Path.DirectorySeparatorChar;
		}
	}

	public static string LangDirectory
	{
		get
		{
			string dllDirectory = DllDirectory;
			return dllDirectory + "Language" + Path.DirectorySeparatorChar;
		}
	}

	public CKernel()
	{
		m_PortChanged = false;
		LastLogMessage = "";
		m_Version = 1u + "." + 9u.ToString("00");
		Preferences = new Config(DllDirectory, "config.xml", "0.02", "lphantKernel");
		Preferences.PropertyChanged += OnPropertyChanged;
		Preferences.PropertyDefaults += OnGetDefaultProperty;
		Preferences.PropertyLoaded += OnPropertyLoaded;
		Preferences.LoadProperties();
		Globalization = new Globalization(LangDirectory, "kernel_", "xml", Preferences.GetString("Language"));
		SourcesOld = new CSourcesOld();
		Listener = new CListener();
		ConnectionsList = new CConnectionsList();
		ServersList = new CServersList();
		FilesList = new CFilesList();
		ClientsList = new CClientsList();
		WebCache = new CWebCache();
		WebCache.StartWebCache();
		InterfaceGateway[0] = new CInterfaceGateway();
		InterfaceGateway[0].apw = true;
		FriendsList = new CFriendsList();
		GlobalStatistics = new CStatistics();
		if (Preferences.GetBool("RemoteControlEnabled"))
		{
			Sremoto = new CRemoting();
		}
		Searchs = new SortedList();
		Queue = new CQueue();
		UDPListener = new CUDPListener();
		CategoriesList = new CCategoriesList();
		WebServer = new CWebServer();
		if (Preferences.GetBool("TelnetInterfaceEnabled"))
		{
			TelnetListener = new CTelnetListener(Preferences.GetUShort("TelnetInterfacePort"));
		}
		httpDownload = new ChttpDownload();
		httpDownload.Downloaded += OnFileDownloaded;
	}

	internal static void StartKernel()
	{
		FilesList.LoadSharedFiles();
		UDPListener.Start();
		Listener.Start();
		if (TelnetListener != null)
		{
			TelnetListener.Start();
		}
		CLog.Log(Constants.Log.Notify, "INIT_KRN", Version);
		LastSearch = 1;
		if (Preferences.GetBool("IPFilterEnabled"))
		{
			IPFilter = new CIPFilter();
			IPFilter.LoadIPFilter(DllDirectory, "ipfilter", 128);
		}
		else
		{
			IPFilter = null;
		}
		if (Preferences.GetBool("DownloadServerMet"))
		{
			httpDownload.DownloadFile(Preferences.GetString("ServerMetUri"), "", "server.met", IsThreaded: false);
		}
		else
		{
			ServersList.Load("", clear: true);
		}
		string[] infoToLog = new string[3] { "version", "log", "statusbar" };
		httpDownload.GetInfoXML("http://www.lphant.com/Messages/vcheck.php?version=" + 109u + "&language=" + Globalization.Language, infoToLog, IsThreaded: true);
		if (Preferences.GetBool("AutoReconnect"))
		{
			ServersList.ConnectToAnyServer();
		}
	}

	~CKernel()
	{
		Preferences.PropertyChanged -= OnPropertyChanged;
		Preferences.PropertyDefaults -= OnGetDefaultProperty;
		Preferences.PropertyLoaded -= OnPropertyLoaded;
		httpDownload.Downloaded -= OnFileDownloaded;
	}

	public void DoReportBug(string exception)
	{
		try
		{
			string address = "http://www.lphant.com/report/bugs.php";
			WebClient webClient = new WebClient();
			NameValueCollection nameValueCollection = new NameValueCollection();
			nameValueCollection.Add("version", 9u.ToString());
			nameValueCollection.Add("exception", exception);
			nameValueCollection.Add("username", Preferences.GetString("UserName", ""));
			byte[] bytes = webClient.UploadValues(address, "POST", nameValueCollection);
			string @string = Encoding.ASCII.GetString(bytes);
			_ = @string == "100";
		}
		catch
		{
		}
	}

	internal void OnFileDownloaded(object sender, EventArgs e)
	{
		ServersList.Load("", clear: false);
	}

	internal void OnGetDefaultProperty(object sender, PropertyDefaultArgs e)
	{
		switch (e.Key)
		{
		case "TCPPort":
			e.Value = (ushort)4662;
			break;
		case "UDPPort":
			e.Value = (ushort)4672;
			break;
		case "UseEmuleProtocol":
			e.Value = true;
			break;
		case "MaxServerFails":
			e.Value = (short)2;
			break;
		case "UserName":
			e.Value = "http://www.lphant.com";
			break;
		case "AutoReconnect":
			e.Value = false;
			break;
		case "ICHEnabled":
			e.Value = true;
			break;
		case "MaxUploadRate":
			e.Value = 10f;
			break;
		case "AutoExtendSearch":
			e.Value = true;
			break;
		case "ID":
			e.Value = 0u;
			break;
		case "MaxDownloadRate":
			e.Value = 55f;
			break;
		case "MaxConnections":
			e.Value = 140;
			break;
		case "QueueLength":
			e.Value = 200;
			break;
		case "MaxSourcesPerFile":
			e.Value = 900;
			break;
		case "RemoteControlEnabled":
			e.Value = false;
			break;
		case "DownloadServerMet":
			e.Value = false;
			break;
		case "ServerMetUri":
			e.Value = "http://www.esel-paradies.de/server/best/server.met";
			break;
		case "AllowViewShared":
			e.Value = Constants.AllowViewShared.Nobody;
			break;
		case "UserHash":
		{
			byte[] array4 = new byte[16];
			Random random3 = new Random();
			random3.NextBytes(array4);
			if (Preferences.GetBool("UseEmuleProtocol", defaultvalue: true))
			{
				array4[5] = 14;
				array4[14] = 111;
			}
			e.Value = array4;
			break;
		}
		case "SharedFolders":
		{
			string[] array3 = new string[1];
			Directory.CreateDirectory(DllDirectory + "incoming");
			array3[0] = DllDirectory + "incoming";
			e.Value = array3;
			break;
		}
		case "TempFolders":
		{
			string[] array2 = new string[1];
			Directory.CreateDirectory(DllDirectory + "temp");
			array2[0] = DllDirectory + "temp";
			e.Value = array2;
			break;
		}
		case "RemoteControlPort":
		{
			Random random2 = new Random();
			e.Value = random2.Next(6000, 8000);
			break;
		}
		case "RemotePassword":
		{
			Random random = new Random();
			byte[] array = new byte[10];
			random.NextBytes(array);
			e.Value = HashToString(array);
			break;
		}
		case "Language":
			e.Value = CultureInfo.CurrentCulture.Name;
			break;
		case "OSigEnabled":
			e.Value = false;
			break;
		case "UpdateServerListFromClient":
			e.Value = false;
			break;
		case "UpdateServerListFromServer":
			e.Value = true;
			break;
		case "IPFilterEnabled":
			e.Value = false;
			break;
		case "ReceiveMessageFromFriendOnly":
			e.Value = false;
			break;
		case "CompressionMethod":
			e.Value = "Zip";
			break;
		case "StartNextStoppedFile":
			e.Value = false;
			break;
		case "WebCacheEnabled":
			e.Value = false;
			break;
		case "WebCacheProxy":
			e.Value = "";
			break;
		case "WebCacheProxyPort":
			e.Value = (ushort)3128;
			break;
		case "WebInterfaceEnabled":
			e.Value = false;
			break;
		case "TelnetInterfaceEnabled":
			e.Value = false;
			break;
		case "TelnetInterfacePort":
			e.Value = (ushort)2003;
			break;
		case "UseSyncSockets":
			e.Value = false;
			break;
		}
	}

	internal void OnPropertyChanged(object sender, PropertyEventArgs e)
	{
		if (e.Key == "MaxDownloadRate")
		{
			float @float = Preferences.GetFloat("MaxUploadRate");
			float num = (float)e.NewValue;
			if (num < 1f)
			{
				e.NewValue = 1f;
			}
			if (@float * 4f < num && @float < 9f)
			{
				e.NewValue = @float * 4f;
			}
		}
		if (e.Key == "MaxUploadRate")
		{
			float num2 = (float)e.NewValue;
			float float2 = Preferences.GetFloat("MaxDownloadRate");
			if (num2 < 1f)
			{
				e.NewValue = 1f;
			}
			if (num2 * 4f < float2 && num2 < 9f)
			{
				Preferences.SetProperty("MaxDownloadRate", num2 * 4f, raise: false);
			}
		}
		if (e.Key == "RemotePassword")
		{
			MD5 mD = MD5.Create();
			byte[] array = null;
			string text = (string)e.NewValue;
			array = new byte[text.Length];
			for (int i = 0; i < text.Length; i++)
			{
				array[i] = Convert.ToByte(text[i]);
			}
			byte[] hash = mD.ComputeHash(array);
			e.NewValue = HashToString(hash);
		}
		if (e.Key == "Language")
		{
			Globalization.Language = e.NewValue.ToString();
		}
		if (e.Key == "IPFilterEnabled")
		{
			if ((bool)e.NewValue)
			{
				IPFilter = new CIPFilter();
				IPFilter.LoadIPFilter(DllDirectory, "ipfilter", 128);
			}
			else
			{
				IPFilter = null;
			}
		}
		if (e.Key == "TCPPort")
		{
			m_PortChanged = true;
			if (e.NewValue != e.OldValue)
			{
				Listener.Stop();
				Listener = new CListener((ushort)e.NewValue);
				Listener.Start();
				ServersList.ConnectToAnyServer();
				ServersList.ConnectToAnyServer();
			}
		}
		if (e.Key == "UDPPort" && e.NewValue != e.OldValue)
		{
			UDPListener.Close();
			UDPListener = new CUDPListener();
			UDPListener.Start();
		}
		if (e.Key == "TempFolders")
		{
			ArrayList arrayList = new ArrayList((Array)e.NewValue);
			ArrayList arrayList2 = new ArrayList((Array)e.OldValue);
			foreach (string item in (Array)e.OldValue)
			{
				if (!arrayList.Contains(item))
				{
					FilesList.RemoveIncompleteFolder(item);
				}
			}
			foreach (string item2 in (Array)e.NewValue)
			{
				if (!arrayList2.Contains(item2))
				{
					FilesList.AddNewIncompleteFolder(item2);
				}
			}
		}
		if (e.Key == "SharedFolders")
		{
			string text4 = "";
			string text5 = "";
			foreach (string item3 in (Array)e.OldValue)
			{
				text4 += item3;
			}
			foreach (string item4 in (Array)e.NewValue)
			{
				text5 += item4;
			}
			if (text4 != text5)
			{
				FilesList.RefreshSharedList();
			}
		}
		if (e.Key == "WebCacheEnabled" || e.Key == "WebCacheProxy" || e.Key == "WebCacheProxyPort")
		{
			WebCache.ReStartWebCache();
		}
		if (e.Key == "TelnetInterfaceEnabled")
		{
			if (!(bool)e.NewValue)
			{
				if (TelnetListener != null)
				{
					TelnetListener.Stop();
				}
				TelnetListener = null;
			}
			else if ((bool)e.OldValue != (bool)e.NewValue)
			{
				if (TelnetListener != null)
				{
					TelnetListener.Stop();
				}
				TelnetListener = new CTelnetListener(Preferences.GetUShort("TelnetInterfacePort"));
				TelnetListener.Start();
			}
		}
		if (e.Key == "TelnetInterfacePort")
		{
			if (TelnetListener != null)
			{
				TelnetListener.Stop();
			}
			TelnetListener = new CTelnetListener((ushort)e.NewValue);
			TelnetListener.Start();
		}
	}

	internal void OnPropertyLoaded(object sender, PropertyLoadedArgs e)
	{
		float @float = Preferences.GetFloat("MaxUploadRate");
		float float2 = Preferences.GetFloat("MaxDownloadRate");
		if (@float * 4f < float2 && @float < 9f)
		{
			Preferences.SetProperty("MaxDownloadRate", @float * 4f, raise: false);
		}
	}

	internal static void CloseKernel()
	{
		CategoriesList.Save();
		if (m_PortChanged)
		{
			Preferences.SetProperty("ID", 0);
		}
		Preferences.SaveProperties();
		Listener.Stop();
		if (TelnetListener != null)
		{
			TelnetListener.Stop();
		}
		ConnectionsList.CloseAll();
		WebCache.EndWebCache();
		Preferences.SetProperty("AutoReconnect", false);
		ServersList.Save("");
		FilesList.CloseDownloads("", stop: true);
		FilesList.SaveList("");
		Queue.Clean(stop: true);
		if (ServersList.ActiveServer != null)
		{
			ServersList.ActiveServer.Disconnect();
		}
		FilesList.CancelFilesHashing();
	}

	internal bool StartServer()
	{
		return Listener.Start();
	}

	internal void StopServer()
	{
		Listener.Stop();
	}

	internal int ConnectedClientsNumber()
	{
		return ConnectionsList.Count();
	}

	internal static string HashToString(byte[] Hash)
	{
		string text = BitConverter.ToString(Hash);
		return text.Replace("-", "");
	}

	internal static byte[] StringToHash(string strHash)
	{
		byte[] array = new byte[16];
		for (int i = 0; i != 16; i++)
		{
			array[i] = byte.Parse(strHash.Substring(i * 2, 2), NumberStyles.HexNumber);
		}
		return array;
	}

	internal static bool SameHash(ref byte[] Hash1, ref byte[] Hash2)
	{
		if (Hash1 == null || Hash2 == null)
		{
			return false;
		}
		if (Hash1.Length != Hash2.Length)
		{
			return false;
		}
		if (Hash1[0] == Hash2[0] && Hash1[1] == Hash2[1] && Hash1[2] == Hash2[2] && Hash1[3] == Hash2[3] && Hash1[4] == Hash2[4] && Hash1[5] == Hash2[5] && Hash1[6] == Hash2[6] && Hash1[7] == Hash2[7] && Hash1[8] == Hash2[8] && Hash1[9] == Hash2[9] && Hash1[10] == Hash2[10] && Hash1[11] == Hash2[11] && Hash1[12] == Hash2[12] && Hash1[13] == Hash2[13] && Hash1[14] == Hash2[14])
		{
			return Hash1[15] == Hash2[15];
		}
		return false;
	}

	internal static bool SameCrumb(ref byte[] Hash1, ref byte[] Hash2)
	{
		if (Hash1 == null || Hash2 == null)
		{
			return false;
		}
		if (Hash1.Length != Hash2.Length)
		{
			return false;
		}
		if (Hash1[0] == Hash2[0] && Hash1[1] == Hash2[1] && Hash1[2] == Hash2[2] && Hash1[3] == Hash2[3] && Hash1[4] == Hash2[4] && Hash1[5] == Hash2[5] && Hash1[6] == Hash2[6])
		{
			return Hash1[7] == Hash2[7];
		}
		return false;
	}

	internal static CClient GetClient(ArrayList list, uint ID, ushort port, uint serverIP, byte[] ClientHash)
	{
		CClient result = null;
		lock (list.SyncRoot)
		{
			foreach (CClient item in list)
			{
				byte[] userHash = item.UserHash;
				if (ClientHash != null && userHash != null)
				{
					if (userHash[0] == ClientHash[0] && userHash[1] == ClientHash[1] && userHash[2] == ClientHash[2] && userHash[3] == ClientHash[3] && userHash[4] == ClientHash[4] && userHash[5] == ClientHash[5] && userHash[6] == ClientHash[6] && userHash[7] == ClientHash[7] && userHash[8] == ClientHash[8] && userHash[9] == ClientHash[9] && userHash[10] == ClientHash[10] && userHash[11] == ClientHash[11] && userHash[12] == ClientHash[12] && userHash[13] == ClientHash[13] && userHash[14] == ClientHash[14] && userHash[15] == ClientHash[15])
					{
						result = item;
						break;
					}
				}
				else if (ID > 16777216)
				{
					if (port > 0)
					{
						if (item.UserID == ID && item.Port == port)
						{
							result = item;
							break;
						}
					}
					else if (item.UserID == ID)
					{
						result = item;
						break;
					}
				}
				else if (item.UserID == ID && item.Port == port && item.ServerIP == serverIP)
				{
					result = item;
					break;
				}
			}
		}
		return result;
	}

	internal void ConnectToServer(string strIP, ushort port)
	{
		if (port != 0 && port < 65531)
		{
			CServer cServer = new CServer(strIP, port);
			cServer.Connect();
		}
	}

	internal void ConnectToNetwork()
	{
		ServersList.ConnectToAnyServer();
	}

	internal void SaveServerList()
	{
		ServersList.Save("");
	}

	internal void LoadSharedFiles()
	{
		FilesList.LoadSharedFiles();
	}

	internal static void NewSearch(int searchID, string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
	{
		LastSearch = searchID;
		if (ServersList.ActiveServer == null)
		{
			SearchEnded(searchID);
			return;
		}
		CSearcher value = new CSearcher(searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude);
		Searchs.Add(searchID, value);
	}

	internal static void ExtendSearch(int searchID)
	{
		CSearcher cSearcher = (CSearcher)Searchs[searchID];
		for (int i = 0; i < 5; i++)
		{
			cSearcher?.ExtendSearch();
		}
		if (ServersList.ActiveServer != null)
		{
			ServersList.ActiveServer.QueryMoreResults();
		}
	}

	internal static void DeleteSearch(int searchID)
	{
		((CSearcher)Searchs[searchID])?.CancelSearch();
		Searchs.Remove(searchID);
	}

	internal static string GetSoftwarebyID(uint ID)
	{
		return ID switch
		{
			0u => "eMule", 
			5u => "eMule", 
			1u => "cDonkey", 
			2u => "lMule", 
			3u => "aMule", 
			20u => "lphant", 
			50u => "eDonkeyHybrid", 
			51u => "eDonkey", 
			10u => "mlDonkey", 
			4u => "Shareaza", 
			53u => "old eMule", 
			55u => "?????", 
			_ => "????:" + ID, 
		};
	}

	internal static void NewFile(CElement element)
	{
		InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewFile(file);
			}
		}
	}

	internal static void NewSharedFile(CElement element)
	{
		InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewSharedFile(file);
			}
		}
	}

	internal static void RemovedSharedFile(CElement element)
	{
		InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].RemovedSharedFile(file);
			}
		}
	}

	internal static void NewLogMessage(Constants.Log importance, string strMsg)
	{
		if (importance == Constants.Log.Notify)
		{
			LastLogMessage = strMsg;
		}
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewLogMessage(importance, strMsg);
			}
		}
	}

	internal static void SearchFileModified(CFileFound file, int SearchIndex)
	{
		InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
		interfaceSearchedFile = InterfaceGateway[0].FileFountToInterfaceFileFound(file);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SearchFileModified(interfaceSearchedFile, SearchIndex);
			}
		}
	}

	internal static void NewFileFound(CFileFound file, int SearchIndex)
	{
		InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
		interfaceSearchedFile = InterfaceGateway[0].FileFountToInterfaceFileFound(file);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewFileFound(interfaceSearchedFile, SearchIndex);
			}
		}
	}

	internal static void SearchEnded(int searchID)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SearchEnded(searchID);
			}
		}
	}

	internal static void NewUpload(CClient client)
	{
		InterfaceClient client2 = InterfaceGateway[0].ClientToInterfaceClient(client);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewUpload(client2);
			}
		}
	}

	internal static void NewSource(CClient client, string strDownFileHash)
	{
		InterfaceClient client2 = InterfaceGateway[0].ClientToInterfaceClient(client);
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].NewSource(client2, strDownFileHash);
			}
		}
	}

	internal static void NewServer(CServer server)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SubmitOnNewServer(server);
			}
		}
	}

	internal static void DeleteServer(uint ip, ushort port)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SubmitOnDeleteServer(ip, port);
			}
		}
	}

	internal static void NewSearchTab(int searchID, string tabName)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SubmitOnNewSearchTab(searchID, tabName);
			}
		}
	}

	internal static void NewSearchProgress(int progressPerCent, int searchID)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SubmitOnNewSearchProgress(progressPerCent, searchID);
			}
		}
	}

	internal static void NewChatMessage(CClient client, string message)
	{
		for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
		{
			if (InterfaceGateway[i] != null)
			{
				InterfaceGateway[i].SubmitOnNewChatMessage(client, message);
			}
		}
	}

	internal static void OSig(string filefullpath)
	{
		if (Preferences.GetBool("OSigEnabled"))
		{
			if (filefullpath.Length == 0)
			{
				filefullpath = DllDirectory + "onlinesig.dat";
			}
			FileStream stream;
			try
			{
				stream = File.Open(filefullpath, FileMode.Create, FileAccess.Write, FileShare.None);
			}
			catch
			{
				return;
			}
			StreamWriter streamWriter = new StreamWriter(stream);
			if (ServersList.ActiveServer != null)
			{
				streamWriter.Write("1|");
				streamWriter.Write(ServersList.ActiveServer.Name);
				streamWriter.Write("|");
				streamWriter.Write(ServersList.ActiveServer.IP);
				streamWriter.Write("|");
				streamWriter.Write(ServersList.ActiveServer.Port);
				streamWriter.Write("|");
			}
			else
			{
				streamWriter.Write(0);
			}
			streamWriter.Write("\n");
			streamWriter.Write(FilesList.GlobalDownSpeed);
			streamWriter.Write("|");
			streamWriter.Write(Queue.GetUploadSpeed());
			streamWriter.Write("|");
			streamWriter.Write(Queue.Count);
			streamWriter.Close();
		}
	}
}
