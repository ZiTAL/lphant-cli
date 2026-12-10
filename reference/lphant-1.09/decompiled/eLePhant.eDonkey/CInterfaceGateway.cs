using System;
using System.Collections;
using System.Collections.Specialized;
using System.IO;
using System.Net;
using System.Security.Cryptography;
using eLePhant.TelnetInterface;
using eLePhant.Types;

namespace eLePhant.eDonkey;

[Serializable]
public class CInterfaceGateway : MarshalByRefObject
{
	protected internal bool apw;

	private ListDictionary m_LogList;

	public string Version => CKernel.Version;

	public event FileEvent OnNewFile;

	public event FileEvent OnNewSharedFile;

	public event FileEvent OnRemovedSharedFile;

	public event SourceEvent OnNewSource;

	public event SearchEvent OnNewSearched;

	public event SearchEvent OnModifiedSearched;

	public event ClientEvent OnNewUpload;

	public event LogEvent OnLogMessage;

	public event ServerEvent OnNewServer;

	public event EndSearchEvent OnEndSearch;

	public event IPEvent OnDeleteServer;

	public event SearchTabEvent OnNewSearchTab;

	public event SearchProgressEvent OnNewSearchProgress;

	public event SourceEvent OnNewChatMessage;

	public CInterfaceGateway()
	{
		bool flag = false;
		for (int i = 0; i <= CKernel.InterfaceGateway.Length - 1; i++)
		{
			if (CKernel.InterfaceGateway[i] == null && !flag)
			{
				CKernel.InterfaceGateway[i] = this;
				flag = true;
			}
		}
		if (flag)
		{
		}
	}

	~CInterfaceGateway()
	{
		int i = 0;
		for (; i <= CKernel.InterfaceGateway.Length - 1; i++)
		{
			if (CKernel.InterfaceGateway[i] == this)
			{
				CKernel.InterfaceGateway[i] = null;
			}
		}
	}

	public override object InitializeLifetimeService()
	{
		return null;
	}

	public virtual void SubmitOnNewFile(InterfaceFile file)
	{
		if (this.OnNewFile != null)
		{
			this.OnNewFile(file);
		}
	}

	public virtual void SubmitOnNewSharedFile(InterfaceFile file)
	{
		if (this.OnNewSharedFile != null)
		{
			this.OnNewSharedFile(file);
		}
	}

	public virtual void SubmitOnRemovedSharedFile(InterfaceFile file)
	{
		if (this.OnRemovedSharedFile != null)
		{
			this.OnRemovedSharedFile(file);
		}
	}

	public virtual void SubmitOnNewSource(InterfaceClient source, string strFileHashDescarga)
	{
		if (this.OnNewSource != null)
		{
			this.OnNewSource(source, strFileHashDescarga);
		}
	}

	public virtual void SubmitOnNewSearched(InterfaceSearchedFile file, int SearchIndex)
	{
		if (this.OnNewSearched != null)
		{
			this.OnNewSearched(file, SearchIndex);
		}
	}

	public virtual void SubmitOnEndSearch(int SearchIndex)
	{
		if (this.OnEndSearch != null)
		{
			this.OnEndSearch(SearchIndex);
		}
	}

	public virtual void SubmitOnModifiedSearched(InterfaceSearchedFile file, int SearchIndex)
	{
		if (this.OnModifiedSearched != null)
		{
			this.OnModifiedSearched(file, SearchIndex);
		}
	}

	public virtual void SubmitOnNewUpload(InterfaceClient client)
	{
		if (this.OnNewUpload != null)
		{
			this.OnNewUpload(client);
		}
	}

	public virtual void SubmitOnLogMessage(Constants.Log importance, string strMsg)
	{
		if (this.OnLogMessage != null)
		{
			if (m_LogList != null && m_LogList.Count > 0)
			{
				lock (m_LogList.SyncRoot)
				{
					foreach (object log in m_LogList)
					{
						DictionaryEntry dictionaryEntry = (DictionaryEntry)log;
						this.OnLogMessage((Constants.Log)dictionaryEntry.Value, (string)dictionaryEntry.Key);
					}
					m_LogList.Clear();
				}
			}
			this.OnLogMessage(importance, strMsg);
		}
		else
		{
			if (m_LogList == null)
			{
				m_LogList = new ListDictionary();
			}
			if (!m_LogList.Contains(strMsg))
			{
				m_LogList.Add(strMsg, importance);
			}
		}
	}

	internal virtual void SubmitOnNewServer(CServer server)
	{
		if (this.OnNewServer != null)
		{
			this.OnNewServer(ServerToInterfaceServer(server));
		}
	}

	internal virtual void SubmitOnDeleteServer(uint ip, ushort port)
	{
		if (this.OnDeleteServer != null)
		{
			this.OnDeleteServer(ip, port);
		}
	}

	internal virtual void SubmitOnNewSearchTab(int searchID, string tabName)
	{
		if (this.OnNewSearchTab != null)
		{
			this.OnNewSearchTab(searchID, tabName);
		}
	}

	internal virtual void SubmitOnNewSearchProgress(int progressPerCent, int searchID)
	{
		if (this.OnNewSearchProgress != null)
		{
			this.OnNewSearchProgress(progressPerCent, searchID);
		}
	}

	internal virtual void SubmitOnNewChatMessage(CClient client, string message)
	{
		if (this.OnNewChatMessage != null)
		{
			this.OnNewChatMessage(ClientToInterfaceClient(client), message);
		}
	}

	private int ByteCompare(byte[] b1, byte[] b2)
	{
		for (int i = 0; i < b1.Length; i++)
		{
			if (b1[i] < b2[i])
			{
				return -1;
			}
			if (b1[i] > b2[i])
			{
				return 1;
			}
		}
		return 0;
	}

	public bool CheckPw(string cpw)
	{
		MD5 mD = MD5.Create();
		byte[] array = null;
		string text = cpw;
		array = new byte[text.Length];
		for (int i = 0; i < text.Length; i++)
		{
			array[i] = Convert.ToByte(text[i]);
		}
		byte[] hash = mD.ComputeHash(array);
		cpw = CKernel.HashToString(hash);
		if (cpw == CKernel.Preferences.GetString("RemotePassword"))
		{
			apw = true;
			return true;
		}
		return false;
	}

	internal void NewFile(InterfaceFile file)
	{
		if (apw && file != null)
		{
			SubmitOnNewFile(file);
		}
	}

	internal void NewSharedFile(InterfaceFile file)
	{
		if (apw && file != null)
		{
			SubmitOnNewSharedFile(file);
		}
	}

	internal void RemovedSharedFile(InterfaceFile file)
	{
		if (apw && file != null)
		{
			SubmitOnRemovedSharedFile(file);
		}
	}

	public void NewLogMessage(Constants.Log importance, string strMsg)
	{
		if (apw)
		{
			SubmitOnLogMessage(importance, strMsg);
		}
	}

	internal void NewSource(InterfaceClient client, string strDownFileHash)
	{
		if (apw && client != null)
		{
			SubmitOnNewSource(client, strDownFileHash);
		}
	}

	internal void NewUpload(InterfaceClient client)
	{
		if (apw && client != null)
		{
			SubmitOnNewUpload(client);
		}
	}

	internal void NewFileFound(InterfaceSearchedFile filefound, int searchID)
	{
		if (apw && filefound != null)
		{
			SubmitOnNewSearched(filefound, searchID);
		}
	}

	internal void SearchEnded(int searchID)
	{
		if (apw)
		{
			SubmitOnEndSearch(searchID);
		}
	}

	internal void SearchFileModified(InterfaceSearchedFile filefound, int searchID)
	{
		if (apw && filefound != null)
		{
			SubmitOnModifiedSearched(filefound, searchID);
		}
	}

	public InterfaceFile GetDownloadFile(string Hash)
	{
		if (apw)
		{
			CElement element = CKernel.FilesList[CKernel.StringToHash(Hash)];
			return FileToInterfaceFile(element);
		}
		return null;
	}

	private InterfaceComment CommentToInterfaceComment(CedonkeyComment Comment)
	{
		InterfaceComment interfaceComment = new InterfaceComment();
		interfaceComment.ClientName = Comment.userName;
		interfaceComment.Comment = Comment.strComment;
		interfaceComment.Rating = Comment.rating.ToString();
		return interfaceComment;
	}

	public InterfaceComment[] GetComments(string strFileHash)
	{
		CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
		if (cElement == null)
		{
			return null;
		}
		InterfaceComment interfaceComment = null;
		int num = 0;
		if (cElement.File != null && cElement.File.Comment != null && cElement.File.Comment.Length > 0)
		{
			interfaceComment = new InterfaceComment();
			interfaceComment.ClientName = CKernel.Preferences.GetString("UserName");
			interfaceComment.Rating = "";
			interfaceComment.Comment = cElement.File.Comment;
			num = 1;
		}
		if (cElement.Comments != null && cElement.Comments.Count > 0)
		{
			num += cElement.Comments.Count;
		}
		if (num == 0)
		{
			return null;
		}
		InterfaceComment[] array = new InterfaceComment[num];
		int num2 = 0;
		if (interfaceComment != null)
		{
			array[0] = interfaceComment;
			num2++;
		}
		if (cElement.Comments != null && cElement.Comments.Count > 0)
		{
			foreach (CedonkeyComment comment in cElement.Comments)
			{
				array[num2] = CommentToInterfaceComment(comment);
				num2++;
			}
		}
		return array;
	}

	internal InterfaceFile FileToInterfaceFile(CElement Element)
	{
		if (apw)
		{
			if (Element == null)
			{
				return null;
			}
			InterfaceFile interfaceFile = new InterfaceFile();
			interfaceFile.Name = Element.File.FileName;
			interfaceFile.CompleteName = Element.File.CompleteName;
			interfaceFile.Size = Element.File.FileSize;
			interfaceFile.BytesDownloaded = Element.File.Transferred;
			interfaceFile.RemainingBytes = Element.File.GetRemainingBytes();
			interfaceFile.Status = (byte)Element.File.FileStatus;
			interfaceFile.ChunksStatus = Element.File.InterfaceChunkStatus;
			interfaceFile.UploadPriority = Element.File.UpPriority;
			interfaceFile.DownloadPriority = Element.File.DownPriority;
			interfaceFile.Gaps = Element.File.Gaps;
			interfaceFile.RequestingBlocks = Element.File.RequestingBlocks;
			interfaceFile.UploadChunksAvaibility = Element.Statistics.UploadAvaibility;
			if (interfaceFile.ChunksStatus.Length == 0)
			{
				interfaceFile.ChunksStatus = new byte[CHash.GetChunksCount(Element.File.FileSize)];
				for (int i = 0; i < interfaceFile.ChunksStatus.Length; i++)
				{
					interfaceFile.ChunksStatus[i] = 0;
				}
			}
			interfaceFile.MaxSources = Element.File.MaxSourcesInt;
			if (Element.SourcesList != null)
			{
				interfaceFile.nSources = (ushort)Element.SourcesList.Count();
				interfaceFile.DownSpeed = Element.SourcesList.GetDownloadSpeed();
				interfaceFile.ChunksAvaibility = Element.SourcesList.GetChunksAvaibility();
				interfaceFile.nValidSources = Element.SourcesList.GetUsableClients();
				interfaceFile.nTransferringSources = Element.SourcesList.GetDownloadingClients();
			}
			else
			{
				interfaceFile.DownSpeed = 0f;
				interfaceFile.nSources = 0;
			}
			interfaceFile.strHash = CKernel.HashToString(Element.File.FileHash);
			if (interfaceFile.Size != 0)
			{
				interfaceFile.PercentCompleted = (decimal)(interfaceFile.Size - interfaceFile.RemainingBytes) / (decimal)interfaceFile.Size;
			}
			else
			{
				interfaceFile.PercentCompleted = 0m;
			}
			interfaceFile.CategoryID = Element.File.CategoryID;
			if (Element.File.FileStatus != Protocol.FileState.Complete)
			{
				interfaceFile.Category = CKernel.CategoriesList[Element.File.CategoryID];
			}
			else
			{
				interfaceFile.Category = "";
			}
			return interfaceFile;
		}
		return null;
	}

	public InterfaceFile[] GetDownloadFileList()
	{
		if (apw)
		{
			InterfaceFile[] array = new InterfaceFile[CKernel.FilesList.Count];
			int num = 0;
			lock (CKernel.FilesList.Values.SyncRoot)
			{
				foreach (CElement value in CKernel.FilesList.Values)
				{
					if (!value.File.Completed)
					{
						array[num] = new InterfaceFile();
						array[num] = FileToInterfaceFile(value);
						num++;
					}
				}
				return array;
			}
		}
		return null;
	}

	public SFriend[] GetFriends()
	{
		if (apw)
		{
			SFriend[] array = new SFriend[CKernel.FriendsList.List.Count];
			for (int i = 0; i != CKernel.FriendsList.List.Count; i++)
			{
				ref SFriend reference = ref array[i];
				reference = (SFriend)CKernel.FriendsList.List[i];
			}
			return array;
		}
		return null;
	}

	public sFileDetails GetFileDetails(string strFileHash)
	{
		sFileDetails sFileDetails2 = default(sFileDetails);
		if (apw)
		{
			return CKernel.FilesList[CKernel.StringToHash(strFileHash)]?.File.Details ?? sFileDetails2;
		}
		return sFileDetails2;
	}

	public FileStatistics GetFileStatistics(string strFileHash)
	{
		FileStatistics fileStatistics = new FileStatistics();
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement == null)
			{
				return fileStatistics;
			}
			fileStatistics.SessionRequests = cElement.Statistics.SessionRequests;
			fileStatistics.SessionDownload = cElement.Statistics.SessionDownload;
			fileStatistics.SessionDownloadWebCache = cElement.Statistics.SessionDownloadWebCache;
			fileStatistics.SessionUpload = cElement.Statistics.SessionUpload;
			fileStatistics.AvgDownSpeed = cElement.Statistics.GetAvgDown();
			fileStatistics.AvgUpSpeed = cElement.Statistics.GetAvgUp();
			fileStatistics.CompletedTime = cElement.Statistics.TimeCompleted;
		}
		return fileStatistics;
	}

	public InterfaceFile[] GetSharedFileList()
	{
		if (apw)
		{
			InterfaceFile[] array = new InterfaceFile[CKernel.FilesList.Count];
			int num = 0;
			lock (CKernel.FilesList.Values.SyncRoot)
			{
				foreach (CElement value in CKernel.FilesList.Values)
				{
					if (!value.File.Empty)
					{
						array[num] = new InterfaceFile();
						array[num] = FileToInterfaceFile(value);
						num++;
					}
				}
				return array;
			}
		}
		return null;
	}

	public InterfaceClient[] GetFileSources(string strFileHash)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement == null || cElement.SourcesList == null || cElement.SourcesList.Count() == 0)
			{
				return null;
			}
			InterfaceClient[] array = new InterfaceClient[cElement.SourcesList.Count()];
			int num = 0;
			lock (cElement.SourcesList.SyncRoot())
			{
				foreach (CClient sources in cElement.SourcesList)
				{
					array[num] = ClientToInterfaceClient(sources);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	public InterfaceClient[] GetQueuedSourcesList(byte[] fileHashFilter)
	{
		if (apw)
		{
			ArrayList arrayList = new ArrayList();
			lock (CKernel.Queue.List.SyncRoot)
			{
				foreach (CClient item in CKernel.Queue.List)
				{
					if (fileHashFilter == null || CKernel.SameHash(ref fileHashFilter, ref item.UploadElement.File.FileHash))
					{
						arrayList.Add(ClientToInterfaceClient(item));
					}
				}
			}
			InterfaceClient[] array = new InterfaceClient[arrayList.Count];
			for (int i = 0; i < arrayList.Count; i++)
			{
				array[i] = (InterfaceClient)arrayList[i];
			}
			return array;
		}
		return null;
	}

	public InterfaceClient[] GetUploadingSources()
	{
		if (apw)
		{
			InterfaceClient[] array = new InterfaceClient[CKernel.Queue.UploadList.Count];
			int num = 0;
			{
				foreach (CClient upload in CKernel.Queue.UploadList)
				{
					array[num] = ClientToInterfaceClient(upload);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	public InterfaceFileNames[] GetFileNamesList(string strFileHash)
	{
		if (!apw)
		{
			return null;
		}
		Hashtable hashtable = new Hashtable();
		CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
		if (cElement == null || cElement.SourcesList == null || cElement.SourcesList.Count() == 0)
		{
			return null;
		}
		ushort num = 0;
		lock (cElement.SourcesList.SyncRoot())
		{
			foreach (CClient sources in cElement.SourcesList)
			{
				if (sources.ClientFileName.Length > 0)
				{
					if (hashtable.ContainsKey(sources.ClientFileName))
					{
						num = (ushort)hashtable[sources.ClientFileName];
						hashtable[sources.ClientFileName] = ++num;
					}
					else
					{
						hashtable[sources.ClientFileName] = (ushort)1;
					}
				}
			}
		}
		InterfaceFileNames[] array = new InterfaceFileNames[hashtable.Count];
		num = 0;
		foreach (string key in hashtable.Keys)
		{
			array[num] = new InterfaceFileNames();
			array[num].FileName = key;
			array[num].nClients = (ushort)hashtable[key];
			num++;
		}
		return array;
	}

	internal InterfaceServer ServerToInterfaceServer(CServer server)
	{
		InterfaceServer interfaceServer = new InterfaceServer();
		interfaceServer.Name = server.Name;
		interfaceServer.IP = new IPAddress(server.IP).ToString();
		interfaceServer.ID = server.IP;
		interfaceServer.Files = server.Files;
		interfaceServer.LastPingTime = server.LastPingTime;
		interfaceServer.Port = server.Port;
		ref DateTime lastConnection = ref interfaceServer.LastConnection;
		lastConnection = new DateTime(server.LastConnection);
		interfaceServer.Users = server.Users;
		interfaceServer.FailedConnections = (byte)server.Fails;
		interfaceServer.Priority = server.Priority;
		return interfaceServer;
	}

	public InterfaceServer GetServer(uint ID)
	{
		CServer cServer = CKernel.ServersList[ID, 0];
		if (cServer == null)
		{
			return null;
		}
		return ServerToInterfaceServer(cServer);
	}

	public InterfaceServer[] GetServerList()
	{
		if (apw)
		{
			InterfaceServer[] array = new InterfaceServer[CKernel.ServersList.Count];
			int num = 0;
			{
				foreach (CServer servers in CKernel.ServersList)
				{
					array[num] = ServerToInterfaceServer(servers);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	internal InterfaceClient ClientToInterfaceClient(CClient Client)
	{
		if (apw)
		{
			InterfaceClient interfaceClient = new InterfaceClient();
			interfaceClient.Name = Client.UserName;
			interfaceClient.DownFileName = Client.ClientFileName;
			if (Client.UploadElement != null && Client.UploadElement.File != null)
			{
				interfaceClient.UpFileName = Client.UploadElement.File.FileName;
			}
			else
			{
				interfaceClient.UpFileName = "";
			}
			interfaceClient.ID = Client.UserID;
			interfaceClient.Port = Client.Port;
			interfaceClient.ServerIP = Client.ServerIP;
			interfaceClient.Software = Client.Software;
			interfaceClient.ModVersion = Client.ModVersion;
			interfaceClient.Version = Client.Version;
			interfaceClient.DownloadState = (byte)Client.DownloadState;
			if (interfaceClient.DownloadState == 1 && Client.IsDownloadingFromWebCache)
			{
				interfaceClient.DownloadState += 100;
			}
			interfaceClient.UploadState = (byte)Client.UploadState;
			if (interfaceClient.UploadState == 4 && Client.IsUploadingToWebCache)
			{
				interfaceClient.UploadState += 100;
			}
			interfaceClient.UploadRequests = Client.UploadRequests;
			interfaceClient.UploadedBytes = Client.UploadedBytes;
			interfaceClient.DownloadedBytes = Client.DownloadedBytes;
			interfaceClient.LastUploadRequest = Client.LastUploadRequest;
			interfaceClient.QueueTime = Client.QueueInTime;
			interfaceClient.DownloadSpeed = (float)Math.Round(Client.DownloadSpeed / 1024f, 1);
			interfaceClient.UploadSpeed = Client.UploadSpeed;
			interfaceClient.DownQR = Client.QRDownload;
			if (Client.QRDownloadPrev == 0)
			{
				interfaceClient.PrevDownQR = interfaceClient.DownQR;
			}
			else
			{
				interfaceClient.PrevDownQR = Client.QRDownloadPrev;
			}
			if (Client.DownFileChunks != null)
			{
				interfaceClient.DownFileChunks = (byte[])Client.DownFileChunks.Clone();
			}
			else
			{
				interfaceClient.DownFileChunks = null;
			}
			if (interfaceClient.DownFileChunks != null)
			{
				int downloadingChunk = Client.DownloadingChunk;
				if (downloadingChunk >= 0 && downloadingChunk < interfaceClient.DownFileChunks.Length)
				{
					interfaceClient.DownFileChunks[Client.DownloadingChunk] = 4;
				}
			}
			interfaceClient.UpFileChunks = Client.UpFileChunks;
			interfaceClient.UserHash = Client.UserHash;
			if (Client.SupportsWebCache)
			{
				interfaceClient.WebCache = Client.WebCacheName;
				if (interfaceClient.WebCache.Length == 0)
				{
					interfaceClient.WebCache = "not configured";
				}
			}
			return interfaceClient;
		}
		return null;
	}

	public InterfaceClient GetClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
	{
		if (apw)
		{
			CClient client = CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash);
			if (client != null)
			{
				InterfaceClient interfaceClient = new InterfaceClient();
				return ClientToInterfaceClient(client);
			}
			return null;
		}
		return null;
	}

	public InterfaceClient GetUploadClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
	{
		if (apw)
		{
			CClient uploadingSource = CKernel.Queue.GetUploadingSource(ID, Port, ServerIP, ClientHash);
			if (uploadingSource != null)
			{
				InterfaceClient interfaceClient = new InterfaceClient();
				return ClientToInterfaceClient(uploadingSource);
			}
			return null;
		}
		return null;
	}

	public InterfaceClient GetDownloadClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, string strDownFileHash)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strDownFileHash)];
			if (cElement == null || cElement.SourcesList == null)
			{
				return null;
			}
			CClient source = cElement.SourcesList.GetSource(ID, Port, ServerIP, ClientHash);
			if (source == null)
			{
				return null;
			}
			InterfaceClient interfaceClient = new InterfaceClient();
			return ClientToInterfaceClient(source);
		}
		return null;
	}

	public void RequestSharedList(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
	{
		if (apw)
		{
			CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash)?.RequestSharedList();
		}
	}

	public void SendChatMessage(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, string message)
	{
		if (apw)
		{
			CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash)?.SendChatMessage(message);
		}
	}

	public void AddFriend(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, ushort ServerPort, string OurName, string Name, string Software, uint Version, bool friendSlot)
	{
		if (apw)
		{
			CKernel.FriendsList.Add(ID, Port, ServerIP, ClientHash, ServerPort, OurName, Name, Software, Version);
		}
	}

	public void ChangeFriendSlotAssigned(uint ID, byte[] ClientHash, ushort Port, bool assigned)
	{
		if (apw)
		{
			CKernel.FriendsList.ChangeFriendSlotAssigned(ID, ClientHash, Port, assigned);
		}
	}

	public void DeleteFriend(byte[] ClientHash, uint ID, ushort Port)
	{
		if (apw)
		{
			CKernel.FriendsList.Delete(ClientHash, ID, Port);
		}
	}

	public void DeleteFile(string strFileHash)
	{
		if (apw)
		{
			CKernel.FilesList.DeleteFile(strFileHash);
		}
	}

	public GlobalStatus GetGlobalStatus()
	{
		if (apw)
		{
			GlobalStatus globalStatus = new GlobalStatus();
			if (CKernel.ServersList.ActiveServer != null)
			{
				globalStatus.ServerName = CKernel.ServersList.ActiveServer.Name;
				globalStatus.ServerFiles = CKernel.ServersList.ActiveServer.Files;
				globalStatus.ServerUsers = CKernel.ServersList.ActiveServer.Users;
			}
			else
			{
				globalStatus.ServerName = CKernel.Globalization["SRV_DISCONNECTED"];
				globalStatus.ServerFiles = 0u;
				globalStatus.ServerUsers = 0u;
			}
			if (CKernel.ServersList.ActiveServer != null)
			{
				globalStatus.UserID = CKernel.ServersList.ActiveServer.UserID;
				globalStatus.IsHighID = CKernel.ServersList.ActiveServer.IsHighID;
			}
			else
			{
				globalStatus.UserID = 0u;
			}
			globalStatus.ActiveConnections = (ushort)CKernel.ConnectionsList.Count();
			globalStatus.DowloadSpeed = CKernel.FilesList.GlobalDownSpeed;
			globalStatus.UploadSpeed = CKernel.Queue.GetUploadSpeed();
			globalStatus.AvgDownSpeed = (float)Math.Round(CKernel.GlobalStatistics.GetAvgDown(), 1);
			globalStatus.AvgUpSpeed = (float)Math.Round(CKernel.GlobalStatistics.GetAvgUp(), 1);
			globalStatus.SessionDownload = CKernel.GlobalStatistics.GetSesionDown();
			globalStatus.SessionUpload = CKernel.GlobalStatistics.GetSessionUp();
			globalStatus.SessionDownloadWebCache = CKernel.GlobalStatistics.GetSesionDownWebCache();
			globalStatus.TotalSources = CKernel.FilesList.TotalSources;
			return globalStatus;
		}
		return null;
	}

	public void ConnectToaServer()
	{
		if (apw)
		{
			CKernel.ServersList.ConnectToAnyServer();
		}
	}

	public bool ConnectToServer(uint ip, ushort port)
	{
		if (apw)
		{
			return CKernel.ServersList.ConnectToServer(ip, port);
		}
		return false;
	}

	public bool DeleteServer(uint ip, ushort port)
	{
		if (apw)
		{
			return CKernel.ServersList.Remove(ip, port);
		}
		return false;
	}

	public void SetServerPriority(uint ip, ushort port, Constants.ServerPriority priority)
	{
		if (apw)
		{
			CKernel.ServersList.SetServerPriority(ip, port, priority);
		}
	}

	public void DownloadFile(InterfaceSearchedFile file, int SearchIndex)
	{
		if (!apw)
		{
			return;
		}
		DownloadElink("ed2k://|file|" + file.Name + "|" + file.Size + "|" + file.strFileHash + "|/", stopped: false);
		if (CKernel.Searchs.Count == 0 || CKernel.Searchs[SearchIndex] == null)
		{
			foreach (CSearcher value in CKernel.Searchs.Values)
			{
				foreach (CFileFound value2 in ((Hashtable)value.Clone()).Values)
				{
					if (value2.Hash == file.strFileHash)
					{
						value2.AddSourcesToFile();
					}
				}
			}
			return;
		}
		CSearcher cSearcher2 = (CSearcher)CKernel.Searchs[SearchIndex];
		foreach (CFileFound value3 in ((Hashtable)cSearcher2.Clone()).Values)
		{
			if (value3.Hash == file.strFileHash)
			{
				if (value3.ResultState == Constants.SearchResultState.New)
				{
					value3.ResultState = Constants.SearchResultState.AlreadyDownloading;
				}
				value3.AddSourcesToFile();
				CKernel.SearchFileModified(value3, SearchIndex);
			}
		}
	}

	public void DownloadElink(string elink, bool stopped)
	{
		if (!apw)
		{
			return;
		}
		CLinks cLinks = new CLinks(elink);
		if (cLinks.IsFileLink)
		{
			CKernel.FilesList.AddFile(cLinks.FileName, cLinks.FileSize, cLinks.FileHash, cLinks.Clients);
			if (stopped)
			{
				CKernel.FilesList.StopFile(cLinks.FileHash);
			}
		}
		else if (cLinks.IsServerLink)
		{
			CKernel.ServersList.Add(cLinks.ServerIP, cLinks.ServerPort);
		}
		else
		{
			CLog.Log(Constants.Log.Notify, "LNK_INVALID", elink);
		}
	}

	public void DownloadServerList(string uri)
	{
		if (apw)
		{
			CKernel.httpDownload.DownloadFile(uri, "", "server.met", IsThreaded: true);
		}
	}

	public void StartKernel()
	{
		CKernel.StartKernel();
	}

	public void CloseKernel()
	{
		if (apw)
		{
			CKernel.CloseKernel();
		}
	}

	public void Search(int searchID, string condition, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
	{
		if (apw)
		{
			CKernel.NewSearch(searchID, condition, matchAnyWords, type, maxSize, minSize, avaibility, exclude);
		}
	}

	public void ExtendSearch(int SearchIndex)
	{
		if (apw)
		{
			CKernel.ExtendSearch(SearchIndex);
		}
	}

	internal InterfaceSearchedFile FileFountToInterfaceFileFound(CFileFound file)
	{
		if (apw)
		{
			InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
			interfaceSearchedFile = new InterfaceSearchedFile();
			interfaceSearchedFile.Name = file.Name;
			interfaceSearchedFile.Size = file.Size;
			interfaceSearchedFile.strFileHash = file.Hash;
			interfaceSearchedFile.Avaibility = file.Avaibility;
			interfaceSearchedFile.ResultState = file.ResultState;
			interfaceSearchedFile.Codec = file.Codec;
			interfaceSearchedFile.Length = file.Length;
			interfaceSearchedFile.BitRate = file.BitRate;
			interfaceSearchedFile.Completed = file.Complete;
			interfaceSearchedFile.Complete = file.nComplete;
			return interfaceSearchedFile;
		}
		return null;
	}

	public void CancelSearch(int SearchIndex)
	{
		if (apw)
		{
			if (SearchIndex < 0)
			{
				SearchIndex = CKernel.Searchs.Count - 1;
			}
			if (CKernel.Searchs.Count != 0 && CKernel.Searchs[SearchIndex] != null)
			{
				((CSearcher)CKernel.Searchs[SearchIndex])?.CancelSearch();
			}
		}
	}

	public void DeleteSearch(int searchID)
	{
		if (apw)
		{
			CKernel.DeleteSearch(searchID);
		}
	}

	public InterfaceSearchedFile[] GetSearch(int SearchIndex)
	{
		if (apw)
		{
			if (SearchIndex < 0)
			{
				SearchIndex = CKernel.Searchs.Count - 1;
			}
			if (CKernel.Searchs.Count == 0 || CKernel.Searchs.Count <= SearchIndex)
			{
				return null;
			}
			CSearcher cSearcher = (CSearcher)CKernel.Searchs[SearchIndex];
			InterfaceSearchedFile[] array = new InterfaceSearchedFile[cSearcher.Count];
			int num = 0;
			lock (CKernel.Searchs[SearchIndex])
			{
				foreach (CFileFound value in cSearcher.Values)
				{
					array[num] = FileFountToInterfaceFileFound(value);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	public InterfacePreferences GetConfig()
	{
		InterfacePreferences interfacePreferences = new InterfacePreferences();
		interfacePreferences.autoextendSearch = CKernel.Preferences.GetBool("AutoExtendSearch");
		interfacePreferences.Autoreconect = CKernel.Preferences.GetBool("AutoReconnect");
		interfacePreferences.ICHEnabled = CKernel.Preferences.GetBool("ICHEnabled");
		interfacePreferences.maxConnexions = CKernel.Preferences.GetInt("MaxConnections");
		interfacePreferences.maxDownloadRate = CKernel.Preferences.GetFloat("MaxDownloadRate");
		interfacePreferences.maxServerFails = CKernel.Preferences.GetShort("MaxServerFails");
		interfacePreferences.maxSources = CKernel.Preferences.GetInt("MaxSourcesPerFile");
		interfacePreferences.maxUploadRate = CKernel.Preferences.GetFloat("MaxUploadRate");
		interfacePreferences.queueLength = CKernel.Preferences.GetInt("QueueLength");
		interfacePreferences.sharedFolders = CKernel.Preferences.GetStringArray("SharedFolders");
		interfacePreferences.TempFolders = CKernel.Preferences.GetStringArray("TempFolders");
		interfacePreferences.UDPPort = CKernel.Preferences.GetUShort("UDPPort");
		interfacePreferences.TCPPort = CKernel.Preferences.GetUShort("TCPPort");
		interfacePreferences.UseeMuleProtocol = CKernel.Preferences.GetBool("UseEmuleProtocol");
		interfacePreferences.UserName = CKernel.Preferences.GetString("UserName");
		interfacePreferences.UserID = CKernel.Preferences.GetUInt("ID");
		interfacePreferences.RemoteControlEnabled = CKernel.Preferences.GetBool("RemoteControlEnabled");
		interfacePreferences.DownloadServerMet = CKernel.Preferences.GetBool("DownloadServerMet");
		interfacePreferences.ServerMetUri = CKernel.Preferences.GetString("ServerMetUri");
		interfacePreferences.Language = CKernel.Preferences.GetString("Language");
		interfacePreferences.AllowViewShared = (Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody);
		interfacePreferences.RemoteControlPort = CKernel.Preferences.GetInt("RemoteControlPort");
		interfacePreferences.RemoteControlPassword = "*****";
		interfacePreferences.OSigEnabled = CKernel.Preferences.GetBool("OSigEnabled");
		interfacePreferences.IPFilterEnabled = CKernel.Preferences.GetBool("IPFilterEnabled");
		interfacePreferences.StartNextStoppedFile = CKernel.Preferences.GetBool("StartNextStoppedFile");
		interfacePreferences.EnableWebCache = CKernel.Preferences.GetBool("WebCacheEnabled");
		interfacePreferences.WebCacheName = CKernel.Preferences.GetString("WebCacheProxy");
		interfacePreferences.WebCachePort = CKernel.Preferences.GetUShort("WebCacheProxyPort");
		interfacePreferences.WebInterfaceEnabled = CKernel.Preferences.GetBool("WebInterfaceEnabled");
		interfacePreferences.TelnetInterfaceEnabled = CKernel.Preferences.GetBool("TelnetInterfaceEnabled");
		interfacePreferences.TelnetInterfacePort = CKernel.Preferences.GetUShort("TelnetInterfacePort");
		if (interfacePreferences.UserID > 16777216)
		{
			interfacePreferences.IsHighID = true;
		}
		else
		{
			interfacePreferences.IsHighID = false;
		}
		interfacePreferences.AllowedIP = CKernel.Preferences.GetStringArray("AllowedIP");
		interfacePreferences.CompressionMethod = (CompressionType)CKernel.Preferences.GetEnum("CompressionMethod", CompressionType.Zip);
		return interfacePreferences;
	}

	public void SetConfig(InterfacePreferences config)
	{
		CKernel.Preferences.SetProperty("AutoExtendSearch", config.autoextendSearch);
		CKernel.Preferences.SetProperty("AutoReconnect", config.Autoreconect);
		CKernel.Preferences.SetProperty("ICHEnabled", config.ICHEnabled);
		CKernel.Preferences.SetProperty("MaxConnections", config.maxConnexions);
		CKernel.Preferences.SetProperty("MaxServerFails", config.maxServerFails);
		CKernel.Preferences.SetProperty("MaxSourcesPerFile", config.maxSources);
		CKernel.Preferences.SetProperty("MaxUploadRate", config.maxUploadRate);
		CKernel.Preferences.SetProperty("MaxDownloadRate", config.maxDownloadRate);
		ArrayList arrayList = new ArrayList(config.sharedFolders);
		ArrayList arrayList2 = new ArrayList();
		int num = 0;
		foreach (string item in arrayList)
		{
			if (num > 0)
			{
				string path = item;
				if (item.Length > 0 && item[0] == '+')
				{
					path = item.Substring(1);
				}
				if (Directory.Exists(path))
				{
					arrayList2.Add(item);
				}
			}
			else
			{
				arrayList2.Add(item);
			}
			num++;
		}
		CKernel.Preferences.SetProperty("SharedFolders", arrayList2.ToArray(typeof(string)) as string[]);
		arrayList = new ArrayList(config.TempFolders);
		arrayList2 = new ArrayList();
		foreach (string item2 in arrayList)
		{
			if (item2.Length != 0)
			{
				string path2 = item2;
				if (item2[0] == '+')
				{
					path2 = item2.Substring(1);
				}
				if (Directory.Exists(path2))
				{
					arrayList2.Add(item2);
				}
			}
		}
		CKernel.Preferences.SetProperty("TempFolders", arrayList2.ToArray(typeof(string)) as string[]);
		CKernel.Preferences.SetProperty("UDPPort", config.UDPPort);
		CKernel.Preferences.SetProperty("TCPPort", config.TCPPort);
		CKernel.Preferences.SetProperty("UseEmuleProtocol", config.UseeMuleProtocol);
		CKernel.Preferences.SetProperty("UserName", (config.UserName.Length == 0) ? "http://www.lphant.com" : config.UserName);
		CKernel.Preferences.SetProperty("RemoteControlEnabled", config.RemoteControlEnabled);
		CKernel.Preferences.SetProperty("DownloadServerMet", config.DownloadServerMet);
		CKernel.Preferences.SetProperty("ServerMetUri", config.ServerMetUri);
		CKernel.Preferences.SetProperty("Language", config.Language);
		CKernel.Preferences.SetProperty("AllowViewShared", config.AllowViewShared);
		CKernel.Preferences.SetProperty("UseEmuleProtocol", true);
		CKernel.Preferences.SetProperty("AutoExtendSearch", true);
		CKernel.Preferences.SetProperty("RemoteControlPort", config.RemoteControlPort);
		if (config.RemoteControlPassword != "*****")
		{
			CKernel.Preferences.SetProperty("RemotePassword", config.RemoteControlPassword);
		}
		CKernel.Preferences.SetProperty("OSigEnabled", config.OSigEnabled);
		CKernel.Preferences.SetProperty("IPFilterEnabled", config.IPFilterEnabled);
		CKernel.Preferences.SetProperty("CompressionMethod", config.CompressionMethod);
		CKernel.Preferences.SetProperty("AllowedIP", config.AllowedIP);
		CKernel.Preferences.SetProperty("StartNextStoppedFile", config.StartNextStoppedFile);
		CKernel.Preferences.SetProperty("WebCacheEnabled", config.EnableWebCache);
		CKernel.Preferences.SetProperty("WebCacheProxy", config.WebCacheName);
		CKernel.Preferences.SetProperty("WebCacheProxyPort", config.WebCachePort);
		CKernel.Preferences.SetProperty("WebInterfaceEnabled", config.WebInterfaceEnabled);
		CKernel.Preferences.SetProperty("QueueLength", config.queueLength);
		CKernel.Preferences.SetProperty("TelnetInterfaceEnabled", config.TelnetInterfaceEnabled);
		CKernel.Preferences.SetProperty("TelnetInterfacePort", config.TelnetInterfacePort);
		CKernel.Preferences.SaveProperties();
	}

	public void StopFile(string strFileHash)
	{
		if (apw)
		{
			CKernel.FilesList.StopFile(CKernel.StringToHash(strFileHash));
		}
	}

	public void CancelFile(string strFileHash)
	{
		if (apw)
		{
			CKernel.FilesList.CancelFile(strFileHash);
		}
	}

	public void ResumeFile(string strFileHash)
	{
		if (apw)
		{
			CKernel.FilesList.ResumeFile(strFileHash);
		}
	}

	public void SetFileUploadPrioriry(string strFileHash, Constants.Priority priority)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				cElement.File.UpPriority = priority;
			}
		}
	}

	public void SetFileDownloadPrioriry(string strFileHash, Constants.Priority priority)
	{
		if (apw)
		{
			CKernel.FilesList.SetDownloadPriority(strFileHash, priority);
		}
	}

	public void SetFileName(string strFileHash, string newName)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				cElement.File.FileName = newName;
			}
		}
	}

	public void SetFileComment(string strFileHash, string strComment, byte rating)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				cElement.File.Comment = strComment;
				cElement.File.Rating = rating;
			}
		}
	}

	public void GetFileComment(string strFileHash, ref string strComment, ref byte rating)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				strComment = cElement.File.Comment;
				rating = cElement.File.Rating;
			}
		}
	}

	public void RefreshSharedList()
	{
		if (apw)
		{
			CKernel.FilesList.RefreshSharedList();
		}
	}

	public int GetConnectionsNumber()
	{
		if (apw)
		{
			return CKernel.ConnectionsList.Count();
		}
		return 0;
	}

	public InterfaceCategory[] GetCategories()
	{
		if (apw)
		{
			lock (CKernel.CategoriesList.List.SyncRoot)
			{
				InterfaceCategory[] array = new InterfaceCategory[CKernel.CategoriesList.List.Count];
				for (int i = 0; i < CKernel.CategoriesList.List.Count; i++)
				{
					array[i] = CCategoryToInterfaceCategory((CCategory)CKernel.CategoriesList.List[i]);
				}
				return array;
			}
		}
		return null;
	}

	public bool AddorUpdateCategory(uint ID, string name, string auto, uint color, string folder)
	{
		if (apw)
		{
			bool result = CKernel.CategoriesList.AddorUpdateCategory(ID, name, auto, color, folder);
			CKernel.FilesList.CheckAllFilesForAllCategories();
			return result;
		}
		return false;
	}

	public void SetFileCategory(string strFileHash, string category)
	{
		if (apw)
		{
			CKernel.FilesList.SetFileCategory(strFileHash, category);
		}
	}

	public void SetFileMaxSources(string strFileHash, uint maxSources)
	{
		if (apw)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				cElement.File.MaxSources = maxSources;
			}
		}
	}

	public InterfaceCategory GetCategoryByName(string name)
	{
		if (apw)
		{
			return CCategoryToInterfaceCategory(CKernel.CategoriesList.GetCategoryByName(name));
		}
		return null;
	}

	public bool RemoveCategory(uint ID)
	{
		if (apw)
		{
			CKernel.FilesList.UnMarkFilesWithCategory(ID);
			return CKernel.CategoriesList.RemoveCategory(ID);
		}
		return false;
	}

	public InterfaceCategory CCategoryToInterfaceCategory(CCategory category)
	{
		if (category == null)
		{
			return null;
		}
		InterfaceCategory interfaceCategory = new InterfaceCategory();
		interfaceCategory.ID = category.ID;
		interfaceCategory.Name = category.Name;
		interfaceCategory.Color = category.Color;
		interfaceCategory.AutoString = category.AutoString;
		interfaceCategory.Folder = category.Folder;
		return interfaceCategory;
	}

	public DateTime GetKernelStartedTime()
	{
		return CKernel.GlobalStatistics.KernelStartedTime;
	}

	public string GetLocalIP()
	{
		try
		{
			IPHostEntry hostByName = Dns.GetHostByName(Dns.GetHostName());
			return hostByName.AddressList[0].ToString();
		}
		catch
		{
			return "";
		}
	}

	public string GetPublicIP()
	{
		try
		{
			uint uInt = CKernel.Preferences.GetUInt("ID");
			if (uInt < 16777216)
			{
				return "";
			}
			IPAddress iPAddress = new IPAddress(uInt);
			return iPAddress.ToString();
		}
		catch
		{
			return "";
		}
	}

	public void InitializeLocalTelnetSession(Stream out_st, Stream in_st)
	{
		CKernel.LocalTelnetSession = new CTelnetSession(this, out_st, in_st, in_IsLocal: true);
	}
}
