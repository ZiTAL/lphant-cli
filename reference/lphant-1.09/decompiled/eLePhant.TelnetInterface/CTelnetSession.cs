using System;
using System.Collections;
using System.Collections.Specialized;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using eLePhant.Types;
using eLePhant.eDonkey;

namespace eLePhant.TelnetInterface;

public class CTelnetSession
{
	public class FileSorterHelper : IComparable
	{
		public string name;

		public string hash;

		public uint size;

		public uint availability;

		public int CompareTo(object obj)
		{
			FileSorterHelper fileSorterHelper = (FileSorterHelper)obj;
			return hash.CompareTo(fileSorterHelper.hash);
		}
	}

	public class SearchListSorter : IComparer
	{
		public string orderValue = "avaibility";

		public int sortOrder = -1;

		public SortedList listToSort = null;

		public int Compare(object x, object y)
		{
			if (x == null || y == null)
			{
				return 0;
			}
			FileSorterHelper fileSorterHelper = (FileSorterHelper)x;
			FileSorterHelper fileSorterHelper2 = (FileSorterHelper)y;
			switch (orderValue)
			{
			case "size":
				if (fileSorterHelper.size > fileSorterHelper2.size)
				{
					return sortOrder;
				}
				if (fileSorterHelper.size < fileSorterHelper2.size)
				{
					return -sortOrder;
				}
				return 0;
			case "availability":
				if (fileSorterHelper.availability > fileSorterHelper2.availability)
				{
					return sortOrder;
				}
				if (fileSorterHelper.availability < fileSorterHelper2.availability)
				{
					return -sortOrder;
				}
				return 0;
			default:
				return sortOrder * string.Compare(fileSorterHelper.name, fileSorterHelper2.name);
			}
		}
	}

	private const string LPHANT_PROMPT = "lphant> ";

	private const string ANSI_RED = "31m";

	private const string ANSI_LIGHRED = "1;31m";

	private const string ANSI_GREEN = "32m";

	private const string ANSI_LIGHGREEN = "1;32m";

	private const string ANSI_YELLOW = "33m";

	private const string ANSI_BLUE = "34m";

	private const string ANSI_MAGENTA = "35m";

	private const string ANSI_CYAN = "36m";

	private const string ANSI_BOLD = "1m";

	private const int PAGES = 20;

	private CInterfaceGateway krnGateway;

	private int m_SearchCount;

	private bool m_closing;

	private bool m_connecting = false;

	private bool m_lock = false;

	private InterfacePreferences pref;

	private bool m_paging = false;

	private SearchListSorter searchSorter;

	private byte m_MaxPagingTime = 20;

	private DateTime m_LastPaging;

	private string line = "";

	private Stream m_OutStream;

	private Stream m_InStream;

	private SortedList m_SearchList;

	private InterfaceServer[] m_ServerList;

	private SortedList m_FilesList;

	private SortedList m_SharedFilesList;

	private StringCollection m_LogMessage = new StringCollection();

	private bool m_IsLocal;

	public CTelnetSession(CInterfaceGateway in_krnGateway, Stream out_st, Stream in_st, bool in_IsLocal)
	{
		m_IsLocal = in_IsLocal;
		krnGateway = in_krnGateway;
		m_OutStream = out_st;
		m_InStream = in_st;
		m_SearchCount = 10000;
		if (!m_IsLocal)
		{
			try
			{
				m_WriteLine("lphant v" + CKernel.Version + " telnet interface");
				int num = 0;
				bool flag = false;
				char c = Encoding.ASCII.GetChars(new byte[1] { 27 }, 0, 1)[0];
				while (num < 3 && !flag)
				{
					m_WriteColor("Password:", "37;40m");
					m_Write(c + "[30;40m");
					string text = m_ReadLine();
					if (m_closing)
					{
						num = 10;
					}
					if (text.Length > 0)
					{
						flag = krnGateway.CheckPw(text);
						num++;
					}
				}
				if (!flag)
				{
					return;
				}
				m_Write(c + "[37;40m");
			}
			catch
			{
				return;
			}
		}
		krnGateway.OnLogMessage += m_OnLogMessage;
		krnGateway.OnNewSearched += m_OnNewSearched;
		krnGateway.OnEndSearch += m_OnEndSearch;
		pref = krnGateway.GetConfig();
		m_DisplayStart();
		m_ProcessCommand("");
		if (!m_IsLocal)
		{
			m_WriteLine("Disconnecting lphant...");
		}
		DisconnectSession();
	}

	public void AbortRead()
	{
		m_InStream.Close();
	}

	public void DisconnectSession()
	{
		krnGateway.OnLogMessage -= m_OnLogMessage;
		krnGateway.OnNewSearched -= m_OnNewSearched;
	}

	private bool m_ProcessCommand(string line)
	{
		m_closing = false;
		while (!m_closing)
		{
			line = "";
			if (!m_paging || m_MaxPagingTimeReach())
			{
				m_DisplayPrompt();
				line = m_ReadLine();
			}
			switch (line)
			{
			case "exit":
			case "quit":
			case "bye":
			case "close":
				m_closing = true;
				return false;
			case "help":
				m_DisplayHelp();
				continue;
			}
			if (line.StartsWith("connect"))
			{
				if (line.Length == 7)
				{
					m_connecting = true;
					krnGateway.ConnectToaServer();
				}
				else if (m_ServerList == null)
				{
					m_WriteLine("Send 'servers' command before");
				}
				else if (m_ServerList.Length > 0)
				{
					try
					{
						m_connecting = true;
						int num = int.Parse(line.Substring(8));
						InterfaceServer interfaceServer = m_ServerList[num];
						krnGateway.ConnectToServer(interfaceServer.ID, interfaceServer.Port);
					}
					catch
					{
						m_WriteLine("Bad argument");
						m_connecting = false;
					}
				}
			}
			else if (line.StartsWith("files"))
			{
				m_FilesList = new SortedList();
				InterfaceFile[] downloadFileList = krnGateway.GetDownloadFileList();
				foreach (InterfaceFile interfaceFile in downloadFileList)
				{
					if (interfaceFile != null)
					{
						FileSorterHelper fileSorterHelper = new FileSorterHelper();
						fileSorterHelper.name = interfaceFile.Name;
						fileSorterHelper.hash = interfaceFile.strHash;
						fileSorterHelper.size = interfaceFile.Size;
						fileSorterHelper.availability = interfaceFile.MaxSources;
						m_FilesList.Add(fileSorterHelper, interfaceFile);
					}
				}
				m_DisplayFilesList(20, line);
			}
			else if (line == "shared")
			{
				m_SharedFilesList = new SortedList();
				InterfaceFile[] downloadFileList = krnGateway.GetSharedFileList();
				foreach (InterfaceFile interfaceFile2 in downloadFileList)
				{
					if (interfaceFile2 != null)
					{
						FileSorterHelper fileSorterHelper2 = new FileSorterHelper();
						fileSorterHelper2.name = interfaceFile2.Name;
						fileSorterHelper2.hash = interfaceFile2.strHash;
						fileSorterHelper2.size = interfaceFile2.Size;
						fileSorterHelper2.availability = interfaceFile2.MaxSources;
						m_SharedFilesList.Add(fileSorterHelper2, interfaceFile2);
					}
				}
				m_DisplaySharedFilesList(20);
			}
			else if (line.StartsWith("sources "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					bool filterDownloading = false;
					if (line.IndexOf("/D") >= 0)
					{
						filterDownloading = true;
						line = line.Replace(" /D", "");
					}
					int num2 = int.Parse(line.Substring(8));
					if (num2 <= m_FilesList.Count)
					{
						InterfaceFile interfaceFile3 = (InterfaceFile)m_FilesList.GetByIndex(num2);
						InterfaceClient[] fileSources = krnGateway.GetFileSources(interfaceFile3.strHash);
						if (fileSources == null)
						{
							m_WriteLine("No sources found");
						}
						else
						{
							m_DisplayClients(fileSources, 20, filterDownloading);
						}
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("cancel "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					int num3 = int.Parse(line.Substring(7));
					if (num3 <= m_FilesList.Count)
					{
						InterfaceFile interfaceFile4 = (InterfaceFile)m_FilesList.GetByIndex(num3);
						m_WriteLine("File will be deleted : " + interfaceFile4.Name);
						m_WriteColor("Delete (y/n) : ", "1;31m");
						StreamReader streamReader = new StreamReader(m_InStream, Encoding.Default);
						string text = streamReader.ReadLine();
						if (text.ToLower() == "y")
						{
							krnGateway.CancelFile(interfaceFile4.strHash);
						}
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("stop "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					if (line.IndexOf("/all") > 0)
					{
						m_WriteLine("All the files will be stopped !");
						m_WriteColor("Stop all (y/n) : ", "1;31m");
						string text2 = m_ReadLine();
						if (!(text2.ToLower() == "y"))
						{
							continue;
						}
						foreach (InterfaceFile value in m_FilesList.Values)
						{
							krnGateway.StopFile(value.strHash);
						}
						continue;
					}
					int num4 = int.Parse(line.Substring(5));
					if (num4 <= m_FilesList.Count)
					{
						InterfaceFile interfaceFile6 = (InterfaceFile)m_FilesList.GetByIndex(num4);
						m_WriteLine("File will be stopped : " + interfaceFile6.Name);
						m_WriteColor("Stop (y/n) : ", "1;31m");
						StreamReader streamReader2 = new StreamReader(m_InStream, Encoding.Default);
						string text3 = streamReader2.ReadLine();
						if (text3.ToLower() == "y")
						{
							krnGateway.StopFile(interfaceFile6.strHash);
						}
					}
				}
				catch (Exception ex)
				{
					m_WriteLine("Bad argument" + ex.ToString());
				}
			}
			else if (line.StartsWith("resume "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					if (line.IndexOf("/all") > 0)
					{
						m_WriteLine("All the files will be resumed !");
						m_WriteColor("Resume all (y/n) : ", "1;31m");
						string text4 = m_ReadLine();
						if (!(text4.ToLower() == "y"))
						{
							continue;
						}
						foreach (InterfaceFile value2 in m_FilesList.Values)
						{
							krnGateway.ResumeFile(value2.strHash);
						}
						continue;
					}
					int num5 = int.Parse(line.Substring(7));
					if (num5 <= m_FilesList.Count)
					{
						InterfaceFile interfaceFile8 = (InterfaceFile)m_FilesList.GetByIndex(num5);
						m_WriteLine("File will be resumed : " + interfaceFile8.Name);
						m_WriteColor("Resume (y/n) : ", "1;31m");
						string text5 = m_ReadLine();
						if (text5.ToLower() == "y")
						{
							krnGateway.ResumeFile(interfaceFile8.strHash);
						}
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("fileinfo "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					int num6 = int.Parse(line.Substring(9));
					if (num6 <= m_FilesList.Count)
					{
						InterfaceFile file = (InterfaceFile)m_FilesList.GetByIndex(num6);
						m_DisplayFileInfo(file);
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("filenames "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					int num7 = int.Parse(line.Substring(10));
					if (num7 <= m_FilesList.Count)
					{
						InterfaceFile file2 = (InterfaceFile)m_FilesList.GetByIndex(num7);
						m_DisplayFileNames(file2);
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("filecomments "))
			{
				if (m_FilesList == null)
				{
					m_WriteLine("Send 'files' command before");
					continue;
				}
				if (m_FilesList.Count <= 0)
				{
					continue;
				}
				try
				{
					int num8 = int.Parse(line.Substring(13));
					if (num8 <= m_FilesList.Count)
					{
						InterfaceFile file3 = (InterfaceFile)m_FilesList.GetByIndex(num8);
						m_DisplayFileComments(file3);
					}
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line == "uploads")
			{
				m_DisplayUploads();
			}
			else if (line == "status")
			{
				m_DisplayStatus();
			}
			else if (line.Length > 9 && line.Substring(0, 8) == "setpass ")
			{
				string text6 = line.Substring(8);
				if (text6.Length == 0)
				{
					m_WriteLine("Password not specified");
					continue;
				}
				pref = krnGateway.GetConfig();
				pref.RemoteControlPassword = text6;
				krnGateway.SetConfig(pref);
				m_WriteLine("New password: " + text6);
			}
			else if (line.StartsWith("ed2k"))
			{
				krnGateway.DownloadElink(line, stopped: false);
			}
			else if (line.StartsWith("search ") && line.Length > 8)
			{
				GlobalStatus globalStatus = krnGateway.GetGlobalStatus();
				if (globalStatus.ServerName == CKernel.Globalization["SRV_DISCONNECTED"])
				{
					m_WriteLine("You are not connected. Connect to a server first.");
					continue;
				}
				m_SearchList = new SortedList();
				string text7 = line.Substring(7);
				m_connecting = false;
				krnGateway.Search(m_SearchCount, text7, matchAnyWords: false, "", 0u, 0u, 0u, "");
				m_SearchCount++;
				m_WriteLine("Searching for " + text7 + ". Use displaysearch command to view the search results");
			}
			else if (line.StartsWith("displaysearch"))
			{
				if (line == "displaysearch")
				{
					m_DisplaySearchList(20);
					continue;
				}
				Regex regex = new Regex("displaysearch\\s?(?<paging>\\d+)?\\s?(?<sort>size|availability)?\\s?(?<sortorder>desc|asc)?$", RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
				Match match = regex.Match(line);
				if (match.Success)
				{
					int num9 = 20;
					string text8 = "avaibility";
					string text9 = "desc";
					try
					{
						num9 = int.Parse(match.Result("${paging}"));
					}
					catch
					{
						num9 = 20;
					}
					text8 = match.Result("${sort}");
					text9 = match.Result("${sortorder}");
					m_SortSearchList(text8, text9);
					m_DisplaySearchList(num9);
				}
				else
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("download ") && line.Length > 9)
			{
				if (m_SearchList != null && m_SearchList.Count != 0)
				{
					try
					{
						int index = int.Parse(line.Substring(9));
						krnGateway.DownloadFile((InterfaceSearchedFile)m_SearchList.GetByIndex(index), m_SearchCount);
					}
					catch
					{
						m_WriteLine("Bad value, must a integer");
					}
				}
			}
			else if (line.StartsWith("servers"))
			{
				m_ServerList = krnGateway.GetServerList();
				if (line.Length == 7)
				{
					m_DisplayServerList(20);
					continue;
				}
				try
				{
					int lines = int.Parse(line.Substring(9));
					m_DisplayServerList(lines);
				}
				catch
				{
					m_WriteLine("Bad argument");
				}
			}
			else if (line.StartsWith("setconfig"))
			{
				switch (line)
				{
				case "setconfig/?":
				case "setconfig /?":
				case "setconfig help":
				case "setconfig -h":
					m_SetConfigHelp();
					break;
				default:
					m_SetConfig(line);
					break;
				}
			}
			else if (line == "config")
			{
				m_DisplayConfig();
			}
			else if (line.StartsWith("priority"))
			{
				m_SetPriority(line);
			}
			else if (line == "threads")
			{
				int workerThreads = 0;
				int completionPortThreads = 0;
				ThreadPool.GetAvailableThreads(out workerThreads, out completionPortThreads);
				m_WriteLine("Available threads: " + workerThreads + " " + completionPortThreads);
			}
			else if (line == "memory")
			{
				GC.Collect();
				m_WriteLine(".NET mem usage: " + GC.GetTotalMemory(forceFullCollection: true) / 1024 + " KB");
			}
			else
			{
				m_WriteLine("Unknown command or bad argument: " + line);
			}
		}
		return false;
	}

	private void m_WriteLine()
	{
		m_WriteLine("");
	}

	private void m_WriteLine(string line)
	{
		try
		{
			byte[] bytes = Encoding.Default.GetBytes(line + "\r\n");
			m_OutStream.Write(bytes, 0, bytes.Length);
		}
		catch
		{
			DisconnectSession();
			m_closing = true;
		}
	}

	private string m_ColorString(string words, string color)
	{
		if (m_IsLocal)
		{
			return words;
		}
		string text = "";
		char c = Encoding.ASCII.GetChars(new byte[1] { 27 }, 0, 1)[0];
		text += c;
		return text + "[" + color + words + c + "[0m";
	}

	private void m_WriteLineColor(string line, string color)
	{
		if (m_IsLocal)
		{
			m_WriteLine(line);
		}
		else
		{
			m_WriteColor(line + "\r\n", color);
		}
	}

	private void m_WriteColor(string line, string color)
	{
		if (m_IsLocal)
		{
			m_Write(line);
			return;
		}
		try
		{
			m_OutStream.WriteByte(27);
			byte[] bytes = Encoding.Default.GetBytes("[" + color + line);
			m_OutStream.Write(bytes, 0, bytes.Length);
			m_OutStream.WriteByte(27);
			byte[] bytes2 = Encoding.Default.GetBytes("[0m");
			m_OutStream.Write(bytes2, 0, bytes2.Length);
		}
		catch
		{
			DisconnectSession();
			m_closing = true;
		}
	}

	private void m_Write(string line)
	{
		try
		{
			byte[] bytes = Encoding.Default.GetBytes(line);
			m_OutStream.Write(bytes, 0, bytes.Length);
		}
		catch
		{
			DisconnectSession();
			m_closing = true;
		}
	}

	private string m_ReadLine()
	{
		try
		{
			StreamReader streamReader = new StreamReader(m_InStream, Encoding.Default);
			return streamReader.ReadLine();
		}
		catch
		{
			DisconnectSession();
			m_closing = true;
			return "";
		}
	}

	public void m_OnLogMessage(Constants.Log importance, string strMsg)
	{
		if (strMsg != null && strMsg.Length != 0)
		{
			if (m_paging)
			{
				m_LogMessage.Add(strMsg);
				return;
			}
			m_WriteLineColor("\r\n" + DateTime.Now.ToShortTimeString() + ": " + strMsg, "36m");
			m_DisplayPrompt();
		}
	}

	private void m_OnModifiedSearched(InterfaceSearchedFile file, int searchID)
	{
		if (m_SearchList != null)
		{
			FileSorterHelper fileSorterHelper = new FileSorterHelper();
			fileSorterHelper.hash = file.strFileHash;
			fileSorterHelper.name = file.Name;
			fileSorterHelper.size = file.Size;
			fileSorterHelper.availability = file.Avaibility;
			if (m_SearchList.Contains(fileSorterHelper))
			{
				InterfaceSearchedFile interfaceSearchedFile = (InterfaceSearchedFile)m_SearchList[fileSorterHelper];
				interfaceSearchedFile.Avaibility = file.Avaibility + interfaceSearchedFile.Avaibility;
				fileSorterHelper.availability = interfaceSearchedFile.Avaibility;
			}
		}
	}

	private void m_OnNewSearched(InterfaceSearchedFile file, int searchID)
	{
		if (m_SearchList == null)
		{
			return;
		}
		FileSorterHelper fileSorterHelper = new FileSorterHelper();
		fileSorterHelper.hash = file.strFileHash;
		fileSorterHelper.name = file.Name;
		fileSorterHelper.size = file.Size;
		fileSorterHelper.availability = file.Avaibility;
		try
		{
			if (m_SearchList.Contains(fileSorterHelper))
			{
				InterfaceSearchedFile interfaceSearchedFile = (InterfaceSearchedFile)m_SearchList[fileSorterHelper];
				interfaceSearchedFile.Avaibility = file.Avaibility + interfaceSearchedFile.Avaibility;
				fileSorterHelper.availability = interfaceSearchedFile.Avaibility;
			}
			if (!m_lock)
			{
				m_SearchList.Add(fileSorterHelper, file);
			}
		}
		catch (Exception)
		{
		}
	}

	private void m_OnEndSearch(int searchID)
	{
		if (m_connecting)
		{
			m_connecting = false;
			return;
		}
		m_WriteLine("");
		m_WriteLine("Search completed, to view the results use the command: ");
		m_WriteLine("displaysearch [<n>] [size|availability] [asc|desc]: display the search reaults, 'n' results are displayed");
	}

	private void m_DisplayConfig()
	{
		pref = krnGateway.GetConfig();
		m_WriteLine();
		m_WriteLine(m_ColorString("lphant config", "32m"));
		m_WriteLine(m_ColorString("AutoReconnect : ", "32m") + pref.Autoreconect);
		m_WriteLine(m_ColorString("DownloadServerMet : ", "32m") + pref.DownloadServerMet);
		m_WriteLine(m_ColorString("EnableWebCache : ", "32m") + pref.EnableWebCache);
		m_WriteLine(m_ColorString("ICHEnabled : ", "32m") + pref.ICHEnabled);
		m_WriteLine(m_ColorString("IPFilterEnabled : ", "32m") + pref.IPFilterEnabled);
		m_WriteLine(m_ColorString("IsHighID : ", "32m") + pref.IsHighID);
		m_WriteLine(m_ColorString("Language : ", "32m") + pref.Language.ToString());
		m_WriteLine(m_ColorString("maxConnexions : ", "32m") + pref.maxConnexions);
		m_WriteLine(m_ColorString("maxDownloadRate : ", "32m") + pref.maxDownloadRate);
		m_WriteLine(m_ColorString("maxServerFails : ", "32m") + pref.maxServerFails);
		m_WriteLine(m_ColorString("MaxSourcesPerFile : ", "32m") + pref.maxSources);
		m_WriteLine(m_ColorString("maxUploadRate : ", "32m") + pref.maxUploadRate);
		m_WriteLine(m_ColorString("OSigEnabled : ", "32m") + pref.OSigEnabled);
		m_WriteLine(m_ColorString("QueueLength : ", "32m") + pref.queueLength);
		m_WriteLine(m_ColorString("RemoteControlEnabled : ", "32m") + pref.RemoteControlEnabled);
		m_WriteLine(m_ColorString("RemoteControlPassword : ", "32m") + pref.RemoteControlPassword.ToString());
		m_WriteLine(m_ColorString("RemoteControlPort : ", "32m") + pref.RemoteControlPort);
		m_WriteLine(m_ColorString("ServerMetUri : ", "32m") + pref.ServerMetUri.ToString());
		m_WriteLine(m_ColorString("SharedFolders (the first folder is the incoming folder, '+' means recurse subfolders) : ", "32m") + ((pref.sharedFolders == null) ? "" : string.Join(";", pref.sharedFolders)));
		m_WriteLine(m_ColorString("StartNextStoppedFile : ", "32m") + pref.StartNextStoppedFile);
		m_WriteLine(m_ColorString("TCPPort : ", "32m") + pref.TCPPort);
		m_WriteLine(m_ColorString("TempFolders (new files will be added to the first folder) : ", "32m") + ((pref.TempFolders == null) ? "" : string.Join(",", pref.TempFolders)));
		m_WriteLine(m_ColorString("UDPPort : ", "32m") + pref.UDPPort);
		m_WriteLine(m_ColorString("UseeMuleProtocol : ", "32m") + pref.UseeMuleProtocol);
		m_WriteLine(m_ColorString("UserID : ", "32m") + pref.UserID);
		m_WriteLine(m_ColorString("UserName : ", "32m") + pref.UserName.ToString());
		m_WriteLine(m_ColorString("WebCacheName : ", "32m") + pref.WebCacheName.ToString());
		m_WriteLine(m_ColorString("TelnetInterfaceEnabled : ", "32m") + pref.TelnetInterfaceEnabled);
		m_WriteLine(m_ColorString("TelnetInterfacePort : ", "32m") + pref.TelnetInterfacePort);
		m_WriteLine(m_ColorString("WebCachePort : ", "32m") + pref.WebCachePort);
		m_WriteLine(m_ColorString("WebInterfaceEnabled : ", "32m") + pref.WebInterfaceEnabled);
	}

	private void m_DisplayPrompt()
	{
		if (!m_closing)
		{
			m_WriteColor("lphant> ", "1m");
		}
	}

	private void m_DisplayUploads()
	{
		InterfaceClient[] uploadingSources = krnGateway.GetUploadingSources();
		if (uploadingSources.Length == 0)
		{
			m_WriteLine("No uploads right now.");
			return;
		}
		string color = "1m";
		m_WriteLineColor("+------------------+---------------------------------+------------+-----------+", color);
		m_WriteLineColor("| User name        | File Name                       |   uploaded |     Speed |", color);
		m_WriteLineColor("+------------------+---------------------------------+------------+-----------+", color);
		InterfaceClient[] array = uploadingSources;
		foreach (InterfaceClient interfaceClient in array)
		{
			m_WriteColor("|", color);
			string text = ((interfaceClient.Name.Length <= 18) ? interfaceClient.Name : interfaceClient.Name.Substring(0, 18));
			text = text.PadRight(18, ' ');
			m_Write(text);
			m_WriteColor("| ", color);
			text = ((interfaceClient.UpFileName.Length <= 32) ? interfaceClient.UpFileName : interfaceClient.UpFileName.Substring(0, 32));
			text = text.PadRight(32, ' ');
			m_Write(text);
			m_WriteColor("| ", color);
			text = SizeToString(interfaceClient.UploadedBytes);
			m_Write(text.PadLeft(10, ' '));
			m_WriteColor(" |", color);
			text = (interfaceClient.UploadSpeed + "KB/s").PadLeft(11, ' ');
			m_Write(text);
			m_WriteLineColor("|", color);
		}
	}

	private void m_DisplayFilesList(int lines, string cmd)
	{
		if (m_closing)
		{
			return;
		}
		if (m_FilesList.Count == 0)
		{
			m_WriteLine("No files to download yet.");
		}
		else
		{
			if (line.StartsWith("connect"))
			{
				return;
			}
			uint num = 0u;
			m_SetPaging();
			m_WriteLine();
			lock (m_FilesList.SyncRoot)
			{
				bool flag = cmd.IndexOf("/L") >= 0 || cmd.IndexOf("/D") >= 0;
				string color = "1m";
				if (!flag)
				{
					m_WriteLineColor("+----------------------------------+----------+------+------------+-----------+", color);
					m_WriteLineColor("| n - File Name                    |      size|    % |    Sources |     Speed |", color);
					m_WriteLineColor("+----------------------------------+----------+------+------------+-----------+", color);
				}
				foreach (InterfaceFile value in m_FilesList.Values)
				{
					bool flag2 = true;
					if (cmd.IndexOf("/started") >= 0 && value.Status == 2)
					{
						flag2 = false;
					}
					if (cmd.IndexOf("/stopped") >= 0 && value.Status == 0)
					{
						flag2 = false;
					}
					string text = "";
					if (cmd.IndexOf("/L") >= 0)
					{
						text = "\r\n";
					}
					if (flag2)
					{
						if (!flag)
						{
							m_WriteColor("|", color);
							string text2 = num.ToString();
							if (text2.Length < 2)
							{
								text2 = " " + text2 + " ";
							}
							else if (text2.Length < 3)
							{
								text2 += " ";
							}
							m_Write(text2);
							if (value.Status == 2 || value.Status == 1)
							{
								m_WriteColor("# ", "1;31m");
							}
							else
							{
								m_WriteColor("> ", "1;32m");
							}
							text2 = ((value.Name.Length <= 29) ? value.Name : value.Name.Substring(0, 29));
							text2 = text2.PadRight(29, ' ');
							m_Write(text2);
							m_WriteColor("| ", color);
							text2 = SizeToString(value.Size);
							m_Write(text2.PadLeft(9, ' '));
							m_WriteColor("| ", color);
							text2 = (byte)(value.PercentCompleted * 100m) + "%";
							m_Write(text2.PadLeft(4, ' '));
							m_WriteColor(" |", color);
							text2 = value.nTransferringSources + "/" + value.nValidSources + "/" + value.nSources;
							m_Write(text2.PadLeft(11, ' '));
							m_WriteColor(" |", color);
							text2 = (value.DownSpeed + "KB/s").PadLeft(11, ' ');
							m_Write(text2);
							m_WriteLineColor("|", color);
						}
						else
						{
							m_WriteLine(m_ColorString(num + " - ", "1;31m") + value.Name);
							m_WriteLine((byte)(value.PercentCompleted * 100m) + "%" + text + m_ColorString(" Size:", "32m") + SizeToString(value.Size) + text + m_ColorString(" Trans:", "32m") + SizeToString(value.BytesDownloaded) + text + m_ColorString(" Remaining:", "32m") + SizeToString(value.RemainingBytes) + text + m_ColorString(" Sources:", "32m") + value.nTransferringSources + "/" + value.nValidSources + "/" + value.nSources + text + m_ColorString(" state=", "32m") + value.Status + text + m_ColorString(" prio=", "32m") + value.DownloadPriority.ToString() + text + m_ColorString(" speed=", "32m") + value.DownSpeed + text);
						}
					}
					num++;
					if (lines > 0 && num % lines == 0)
					{
						m_WriteLine("Press Enter");
						m_ReadLine();
					}
				}
			}
			m_UnsetPaging();
		}
	}

	private void m_DisplaySharedFilesList(int lines)
	{
		if (m_closing)
		{
			return;
		}
		if (m_SharedFilesList.Count == 0)
		{
			m_WriteLine("There is no shared files yet.");
			return;
		}
		string color = "1m";
		uint num = 0u;
		m_WriteLineColor("+---------------------------------------+-----------+--------------+----------+", color);
		m_WriteLineColor("| n - File Name                         | Sources   | Status       | Speed    |", color);
		m_WriteLineColor("+---------------------------------------+-----------+--------------+----------+", color);
		lock (m_SharedFilesList.SyncRoot)
		{
			foreach (InterfaceFile value in m_SharedFilesList.Values)
			{
				string text = num + " " + value.Name;
				text = ((text.Length > 37) ? text.Substring(0, 37) : text);
				string text2 = text.PadRight(37, ' ');
				num++;
				text = value.nTransferringSources + "/" + value.nValidSources;
				text = ((text.Length > 9) ? text.Substring(0, 9) : text);
				string text3 = text.PadLeft(9, ' ');
				text = value.Status.ToString();
				text = ((text.Length > 12) ? text.Substring(0, 12) : text);
				string text4 = text.PadRight(12, ' ');
				text = value.DownSpeed.ToString();
				text = ((text.Length > 8) ? text.Substring(0, 8) : text);
				string text5 = text.PadLeft(8, ' ');
				m_WriteColor("| ", color);
				m_Write(text2);
				m_WriteColor(" | ", color);
				m_Write(text3);
				m_WriteColor(" | ", color);
				m_Write(text4);
				m_WriteColor(" | ", color);
				m_Write(text5);
				m_WriteLineColor(" |", color);
			}
		}
	}

	private void m_DisplaySearchList(int lines)
	{
		if (m_closing)
		{
			return;
		}
		if (m_SearchList == null || m_SearchList.Count == 0)
		{
			m_WriteLine("No results to display (" + ((m_SearchList == null) ? "null" : "count = 0") + ").");
		}
		string color = "1m";
		uint num = 0u;
		m_WriteLineColor("+---------------------------------------+---------+----------------+----------+", color);
		m_WriteLineColor("| n - File Name                         | Sources | Size           | Complete |", color);
		m_WriteLineColor("+---------------------------------------+---------+----------------+----------+", color);
		foreach (InterfaceSearchedFile value in m_SearchList.Values)
		{
			string text = num + " " + value.Name;
			num++;
			text = ((text.Length > 37) ? text.Substring(0, 37) : text);
			string text2 = text.PadRight(37, ' ');
			text = value.Avaibility.ToString();
			text = ((text.Length > 7) ? text.Substring(0, 7) : text);
			string text3 = text.PadLeft(7, ' ');
			text = value.Size.ToString();
			text = ((text.Length > 14) ? text.Substring(0, 14) : text);
			string text4 = text.PadLeft(14, ' ');
			text = value.Completed.ToString();
			text = ((text.Length > 8) ? text.Substring(0, 8) : text);
			string text5 = text.PadRight(8, ' ');
			m_WriteColor("| ", color);
			m_Write(text2);
			m_WriteColor(" | ", color);
			m_Write(text3);
			m_WriteColor(" | ", color);
			m_Write(text4);
			m_WriteColor(" | ", color);
			m_Write(text5);
			m_WriteLineColor(" |", color);
		}
	}

	private void m_DisplayServerList(int lines)
	{
		if (m_closing)
		{
			return;
		}
		if (m_ServerList.Length == 0)
		{
			m_WriteLine("The server list is empty.");
			return;
		}
		string color = "1m";
		uint num = 0u;
		m_WriteLineColor("+------------------------------------+------------+----------------+----------+", color);
		m_WriteLineColor("| n - Server Name                    | Users      | Files          | Priority |", color);
		m_WriteLineColor("+------------------------------------+------------+----------------+----------+", color);
		InterfaceServer[] serverList = m_ServerList;
		foreach (InterfaceServer interfaceServer in serverList)
		{
			string text = num.ToString() + " " + interfaceServer.Name + ":" + interfaceServer.Port;
			num++;
			text = ((text.Length > 34) ? text.Substring(0, 34) : text);
			string text2 = text.PadRight(34, ' ');
			text = interfaceServer.Users.ToString();
			text = ((text.Length > 10) ? text.Substring(0, 10) : text);
			string text3 = text.PadLeft(10, ' ');
			text = interfaceServer.Files.ToString();
			text = ((text.Length > 14) ? text.Substring(0, 14) : text);
			string text4 = text.PadLeft(14, ' ');
			text = interfaceServer.Priority.ToString();
			text = ((text.Length > 8) ? text.Substring(0, 8) : text);
			string text5 = text.PadRight(8, ' ');
			m_WriteColor("| ", color);
			m_Write(text2);
			m_WriteColor(" | ", color);
			m_Write(text3);
			m_WriteColor(" | ", color);
			m_Write(text4);
			m_WriteColor(" | ", color);
			m_Write(text5);
			m_WriteLineColor(" |", color);
		}
	}

	private void m_DisplayStatus()
	{
		GlobalStatus globalStatus = krnGateway.GetGlobalStatus();
		m_WriteLine();
		m_WriteLine(m_ColorString("Connected to: ", "32m") + globalStatus.ServerName + " (Files: " + globalStatus.ServerFiles + " Users: " + globalStatus.ServerUsers + ")");
		m_WriteLine(m_ColorString("HighID: ", "32m") + globalStatus.IsHighID);
		m_WriteLine(m_ColorString("Downloaded:", "32m") + SizeToString(globalStatus.SessionDownload) + "(Webcache: " + SizeToString(globalStatus.SessionDownloadWebCache) + ")");
		m_WriteLine(m_ColorString("Uploaded:", "32m") + SizeToString(globalStatus.SessionUpload));
		m_WriteLine(m_ColorString("Avg. Down speed:", "32m") + globalStatus.AvgDownSpeed);
		m_WriteLine(m_ColorString("Download Speed:", "32m") + globalStatus.DowloadSpeed);
		m_WriteLine(m_ColorString("Upload Speed:", "32m") + globalStatus.UploadSpeed);
		m_WriteLine(m_ColorString("Connections:", "32m") + globalStatus.ActiveConnections);
	}

	private void m_SetPriority(string line)
	{
		if (line.StartsWith("priority files "))
		{
			try
			{
				byte b = byte.Parse(line.Substring(15, 1));
				if (b > 3 && b != 5)
				{
					throw new ApplicationException("Too high priority");
				}
				byte index = byte.Parse(line.Substring(17));
				InterfaceFile interfaceFile = (InterfaceFile)m_FilesList.GetByIndex(index);
				krnGateway.SetFileDownloadPrioriry(interfaceFile.strHash, (Constants.Priority)b);
				return;
			}
			catch (ApplicationException ex)
			{
				m_WriteLine(ex.Message);
				m_WriteLine("Bad argument, execute command 'files' before");
				return;
			}
		}
		if (line.StartsWith("priority shared "))
		{
			try
			{
				byte b2 = byte.Parse(line.Substring(16, 1));
				if (b2 > 5)
				{
					throw new ApplicationException("Too high priority");
				}
				byte index2 = byte.Parse(line.Substring(18));
				InterfaceFile interfaceFile2 = (InterfaceFile)m_FilesList.GetByIndex(index2);
				krnGateway.SetFileUploadPrioriry(interfaceFile2.strHash, (Constants.Priority)b2);
				return;
			}
			catch (ApplicationException ex2)
			{
				m_WriteLine(ex2.Message);
				m_WriteLine("Bad argument or priority too high, execute command 'shared' before");
				return;
			}
		}
		if (line.StartsWith("priority servers "))
		{
			try
			{
				byte b3 = byte.Parse(line.Substring(17, 1));
				if (b3 > 2)
				{
					throw new ApplicationException("Too high priority");
				}
				byte b4 = byte.Parse(line.Substring(19));
				InterfaceServer interfaceServer = m_ServerList[b4];
				krnGateway.SetServerPriority(interfaceServer.ID, interfaceServer.Port, (Constants.ServerPriority)b3);
				return;
			}
			catch (ApplicationException ex3)
			{
				m_WriteLine(ex3.Message);
				m_WriteLine("Bad argument or priority too high, execute command 'servers' before");
				return;
			}
		}
		m_WriteLine("Bad argument");
	}

	private void m_SetConfig(string conf)
	{
		Regex regex = new Regex("setconfig\\s(?<param>\\w+)\\s(?<value>.+)$", RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		Match match = regex.Match(conf);
		pref = krnGateway.GetConfig();
		if (match.Success)
		{
			string text = match.Result("${param}");
			string text2 = match.Result("${value}");
			switch (text)
			{
			case "MaxConnections":
			case "RemoteControlPort":
			case "MaxSourcesPerFile":
			case "queueLength":
				try
				{
					int num3 = int.Parse(text2);
					switch (text)
					{
					case "MaxConnections":
						pref.maxConnexions = num3;
						break;
					case "RemoteControlPort":
						pref.RemoteControlPort = num3;
						break;
					case "MaxSourcesPerFile":
						pref.maxSources = num3;
						break;
					case "QueueLength":
						pref.queueLength = num3;
						break;
					}
				}
				catch
				{
					m_WriteLine(text + " must be an integer");
				}
				break;
			case "MaxServerFails":
			case "UDPPort":
			case "TCPPort":
			case "TelnetInterfacePort":
			case "WebCachePort":
				try
				{
					ushort num2 = ushort.Parse(text2);
					switch (text)
					{
					case "MaxServerFails":
						pref.maxServerFails = (short)num2;
						break;
					case "UDPPort":
						pref.UDPPort = num2;
						break;
					case "TCPPort":
						pref.TCPPort = num2;
						break;
					case "TelnetInterfacePort":
						pref.TelnetInterfacePort = num2;
						break;
					case "WebCachePort":
						pref.WebCachePort = num2;
						break;
					}
				}
				catch
				{
					m_WriteLine(text + " must be an ushort");
				}
				break;
			case "UserName":
			case "ServerMetUri":
			case "WebCacheProxy":
			case "Language":
				switch (text)
				{
				case "UserName":
					pref.UserName = text2;
					break;
				case "ServerMetUri":
					pref.ServerMetUri = text2;
					break;
				case "WebCacheProxy":
					pref.WebCacheName = text2;
					break;
				case "Language":
					pref.Language = text2;
					break;
				}
				break;
			case "MaxUploadRate":
			case "MaxDownloadRate":
				try
				{
					float num = float.Parse(text2);
					if (text == "MaxUploadRate")
					{
						pref.maxUploadRate = num;
					}
					else if (text == "MaxDownloadRate")
					{
						pref.maxDownloadRate = num;
					}
				}
				catch
				{
					m_WriteLine(text + " must be a float");
				}
				break;
			case "AutoExtendSearch":
			case "AutoReconnect":
			case "ICHEnabled":
			case "RemoteControlEnabled":
			case "DownloadServerMet":
			case "OSigEnabled":
			case "IPFilterEnabled":
			case "StartNextStoppedFile":
			case "WebInterfaceEnabled":
			case "TelnetInterfaceEnabled":
			case "EnableWebCache":
				try
				{
					bool flag = bool.Parse(text2);
					switch (text)
					{
					case "AutoExtendSearch":
						pref.autoextendSearch = flag;
						break;
					case "AutoReconnect":
						pref.Autoreconect = flag;
						break;
					case "ICHEnabled":
						pref.ICHEnabled = flag;
						break;
					case "RemoteControlEnabled":
						pref.RemoteControlEnabled = flag;
						break;
					case "DownloadServerMet":
						pref.DownloadServerMet = flag;
						break;
					case "OSigEnabled":
						pref.OSigEnabled = flag;
						break;
					case "IPFilterEnabled":
						pref.IPFilterEnabled = flag;
						break;
					case "StartNextStoppedFile":
						pref.StartNextStoppedFile = flag;
						break;
					case "TelnetInterfaceEnabled":
						pref.TelnetInterfaceEnabled = flag;
						break;
					case "WebInterfaceEnabled":
						pref.WebInterfaceEnabled = flag;
						break;
					case "EnableWebCache":
						pref.EnableWebCache = flag;
						break;
					}
				}
				catch
				{
					m_WriteLine(text + " must be a boolean");
				}
				break;
			case "SharedFolders":
			{
				string[] sharedFolders = text2.Split(new char[1] { ';' });
				pref.sharedFolders = sharedFolders;
				break;
			}
			case "TempFolders":
			{
				string[] tempFolders = text2.Split(new char[1] { ';' });
				pref.TempFolders = tempFolders;
				break;
			}
			default:
				m_WriteLine("Bad argument");
				break;
			}
		}
		else
		{
			m_WriteLine("Bad argument");
		}
		krnGateway.SetConfig(pref);
	}

	private void m_SetConfigHelp()
	{
		m_WriteLine("setconfig help");
		m_WriteLine("seconfig /? : this help");
		m_WriteLine("setconfig <parameter> <value>[:string|int|true|false]");
	}

	private void m_DisplayClients(InterfaceClient[] clients, int lines, bool filterDownloading)
	{
		if (m_closing)
		{
			return;
		}
		if (clients.Length == 0)
		{
			m_WriteLine("No clients right now.");
			return;
		}
		string color = "1m";
		uint num = 0u;
		m_WriteLineColor("+----------------------------------------------------+-----------+------------+", color);
		m_WriteLineColor("| n - Name                                           | Queue pos | State      |", color);
		m_WriteLineColor("+----------------------------------------------------+-----------+------------+", color);
		foreach (InterfaceClient interfaceClient in clients)
		{
			if (!filterDownloading || interfaceClient.DownloadState == 1)
			{
				string text = num + " " + interfaceClient.Name;
				text = ((text.Length > 50) ? text.Substring(0, 50) : text);
				string text2 = text.PadRight(50, ' ');
				num++;
				text = interfaceClient.DownQR.ToString();
				text = ((text.Length > 9) ? text.Substring(0, 9) : text);
				string text3 = text.PadLeft(9, ' ');
				text = interfaceClient.DownloadState.ToString();
				text = ((text.Length > 10) ? text.Substring(0, 10) : text);
				string text4 = text.PadLeft(10, ' ');
				m_WriteColor("| ", color);
				m_Write(text2);
				m_WriteColor(" | ", color);
				m_Write(text3);
				m_WriteColor(" | ", color);
				m_Write(text4);
				m_WriteLineColor(" |", color);
			}
		}
	}

	private void m_DisplayFileInfo(InterfaceFile file)
	{
		file = krnGateway.GetDownloadFile(file.strHash);
		FileStatistics fileStatistics = krnGateway.GetFileStatistics(file.strHash);
		m_WriteLineColor("File info :", "32m");
		m_WriteLine(m_ColorString("Name : ", "32m") + file.Name.ToString());
		m_WriteLine(m_ColorString("CompleteName : ", "32m") + file.CompleteName.ToString());
		m_WriteLine(m_ColorString("Category : ", "32m") + file.Category.ToString());
		m_WriteLine(m_ColorString("DownloadPriority : ", "32m") + file.DownloadPriority);
		m_WriteLine(m_ColorString("DownSpeed : ", "32m") + file.DownSpeed);
		m_WriteLine(m_ColorString("MaxSources : ", "32m") + file.MaxSources);
		m_WriteLine(m_ColorString("nSources : ", "32m") + file.nSources);
		m_WriteLine(m_ColorString("nTransferringSources : ", "32m") + file.nTransferringSources);
		m_WriteLine(m_ColorString("PercentCompleted : ", "32m") + (byte)(file.PercentCompleted * 100m));
		m_WriteLine(m_ColorString("RemainingBytes : ", "32m") + SizeToString(file.RemainingBytes));
		m_WriteLine(m_ColorString("Size : ", "32m") + SizeToString(file.Size));
		m_WriteLine(m_ColorString("Status : ", "32m") + file.Status);
		m_WriteLine(m_ColorString("Hash : ", "32m") + file.strHash.ToString());
		m_WriteLine(m_ColorString("UploadPriority : ", "32m") + file.UploadPriority);
		m_WriteLine(m_ColorString("ChunkStatus (# complete, O available, X unavailable: ", "32m"));
		for (int i = 0; i < file.ChunksStatus.Length; i++)
		{
			if (file.ChunksStatus[i] == 3)
			{
				m_WriteColor("#", "1m");
			}
			else if (file.ChunksAvaibility != null && file.ChunksAvaibility.Length >= i && file.ChunksAvaibility[i] > 0)
			{
				m_WriteColor("O", "34m");
			}
			else
			{
				m_WriteColor("X", "1;31m");
			}
		}
		m_WriteLine();
		m_WriteLine();
		m_WriteLine(m_ColorString("Statistic :", "32m"));
		m_WriteLine(m_ColorString("AvgDownSpeed : ", "32m") + fileStatistics.AvgDownSpeed);
		m_WriteLine(m_ColorString("AvgUpSpeed : ", "32m") + fileStatistics.AvgUpSpeed);
		m_WriteLine(m_ColorString("CompletedTime : ", "32m") + ((fileStatistics.CompletedTime > DateTime.MinValue) ? fileStatistics.CompletedTime.ToString() : "Not completed"));
		m_WriteLine(m_ColorString("SessionDownload : ", "32m") + SizeToString(fileStatistics.SessionDownload));
		m_WriteLine(m_ColorString("SessionDownloadWebCache : ", "32m") + SizeToString(fileStatistics.SessionDownloadWebCache));
		m_WriteLine(m_ColorString("SessionRequests : ", "32m") + fileStatistics.SessionRequests);
		m_WriteLine(m_ColorString("SessionUpload : ", "32m") + SizeToString(fileStatistics.SessionUpload));
	}

	private void m_DisplayFileComments(InterfaceFile file)
	{
		InterfaceComment[] comments = krnGateway.GetComments(file.strHash);
		m_WriteLineColor("Comments for file " + file.Name + ":", "32m");
		if (comments == null || comments.Length == 0)
		{
			m_WriteLine("None");
			return;
		}
		m_WriteLine();
		InterfaceComment[] array = comments;
		foreach (InterfaceComment interfaceComment in array)
		{
			m_WriteLine(interfaceComment.ClientName + ": " + interfaceComment.Comment);
		}
	}

	private void m_DisplayFileNames(InterfaceFile file)
	{
		InterfaceFileNames[] fileNamesList = krnGateway.GetFileNamesList(file.strHash);
		m_WriteLineColor("Names for file " + file.Name + ":", "32m");
		if (fileNamesList == null || fileNamesList.Length == 0)
		{
			m_WriteLine("None");
			return;
		}
		m_WriteLine();
		InterfaceFileNames[] array = fileNamesList;
		foreach (InterfaceFileNames interfaceFileNames in array)
		{
			m_WriteLine(interfaceFileNames.nClients + " sources: " + interfaceFileNames.FileName);
		}
	}

	private void m_DisplayHelp()
	{
		m_WriteLine();
		m_WriteLine(m_ColorString("lphant help", "32m"));
		m_WriteLine();
		m_WriteLine(m_ColorString("cancel <n> : ", "32m") + "cancel a specific file, 'n' is the index");
		m_WriteLine(m_ColorString("config : ", "32m") + "display the current config");
		m_WriteLine(m_ColorString("connect [<n>] : ", "32m") + "connect to a server,'n' is the index");
		m_WriteLine(m_ColorString("download <n> : ", "32m") + "download a file after a search, 'n' is the index");
		m_WriteLine(m_ColorString("displaysearch [<n>] [size|availability] [asc|desc]:", "32m") + " display the search, 'n' results are displayed");
		m_WriteLine(m_ColorString("ed2k://|file|<name>|<size>|<hash>|/ : ", "32m") + "download an eLink");
		m_WriteLine(m_ColorString("exit or quit or bye or close : ", "32m") + "exit lphant");
		m_WriteLine(m_ColorString("fileinfo <n> : ", "32m") + "display file information, 'n' is the index");
		m_WriteLine(m_ColorString("filecomments <n> : ", "32m") + "display file comments, 'n' is the index");
		m_WriteLine(m_ColorString("filenames <n> : ", "32m") + "display file names, 'n' is the index");
		m_WriteLine(m_ColorString("files [/started] [/stopped] [/L] [/D]: ", "32m") + "display downloads");
		m_WriteLine(m_ColorString("help : ", "32m") + "this help");
		m_WriteLine(m_ColorString("priority <servers|files|shared> <0|1|2|3|4|5> <n> : ", "32m") + "set a new priority at index 'n'");
		m_WriteLine(m_ColorString("resume [<n>]|[/all] : ", "32m") + "resume a specific file, 'n' is the index, or resume all files");
		m_WriteLine(m_ColorString("servers [<n>] : ", "32m") + "display the servers list, 'n' results are displayed");
		m_WriteLine(m_ColorString("status : ", "32m") + "display lphant status (id, speed,...)");
		m_WriteLine(m_ColorString("search <file name> : ", "32m") + "search for a file");
		m_WriteLine(m_ColorString("setpass <password> : ", "32m") + "set a new password to remote");
		m_WriteLine(m_ColorString("setconfig <parameter> <value> : ", "32m") + "set a new parameter");
		m_WriteLine(m_ColorString("sources <n> [/D]: ", "32m") + "display sources for a specific file, 'n' is the index, /D show only downloading sources");
		m_WriteLine(m_ColorString("stop [<n>]|[/all] : ", "32m") + "stop a specific file, 'n' is the index,or stop all files");
		m_WriteLine(m_ColorString("uploads : ", "32m") + "display uploads");
		m_WriteLine(m_ColorString("shared : ", "32m") + "display your shared files");
	}

	private void m_DisplayStart()
	{
		m_WriteLine("_____________________________________________");
		m_WriteLine();
		m_WriteLine("To control lphant using your browser you must enable it with: 'setconfig WebInterfaceEnabled true'");
		m_WriteLine("and open your browser at http://127.0.0.1:" + pref.TCPPort + "/ to control lphant");
		m_WriteLine("You can set the password for controling lphant with 'setpass mypassword' command");
		m_WriteLine("You can enable auto connect at start up with 'setconfig AutoReconnect True'");
		m_WriteLine("Type 'help' for more help");
		m_WriteLine("_____________________________________________");
		m_WriteLine();
	}

	public static string SizeToString(uint size)
	{
		return SizeToString((ulong)size);
	}

	public static string SizeToString(ulong size)
	{
		if (size == 0)
		{
			return "0";
		}
		StringBuilder stringBuilder = new StringBuilder();
		if (size < 1024)
		{
			stringBuilder.Append(size);
			stringBuilder.Append(" B");
		}
		else if (size >= 1024 && size < 1048576)
		{
			stringBuilder.Append(size / 1024);
			stringBuilder.Append(" KB");
		}
		else if (size >= 1048576 && size < 1073741824)
		{
			stringBuilder.Append(((float)size / 1048576f).ToString("###0.##"));
			stringBuilder.Append(" MB");
		}
		else if (size >= 1073741824)
		{
			stringBuilder.Append(((float)size / 1.0737418E+09f).ToString("###0.##"));
			stringBuilder.Append(" GB");
		}
		return stringBuilder.ToString();
	}

	private void m_SetPaging()
	{
		m_paging = true;
		m_LastPaging = DateTime.Now;
	}

	private void m_UnsetPaging()
	{
		StringEnumerator enumerator = m_LogMessage.GetEnumerator();
		try
		{
			while (enumerator.MoveNext())
			{
				string current = enumerator.Current;
				m_WriteLine(current);
				m_DisplayPrompt();
			}
		}
		finally
		{
			if (enumerator is IDisposable disposable)
			{
				disposable.Dispose();
			}
		}
		m_LogMessage.Clear();
		m_paging = false;
	}

	private void m_LockUnlock()
	{
		m_lock = !m_lock;
	}

	private bool m_MaxPagingTimeReach()
	{
		if (DateTime.Now - m_LastPaging > TimeSpan.FromSeconds((int)m_MaxPagingTime))
		{
			return true;
		}
		return false;
	}

	private void m_SortSearchList(string sort, string sortOrder)
	{
		if (m_SearchList == null)
		{
			return;
		}
		try
		{
			searchSorter = new SearchListSorter();
			searchSorter.orderValue = sort;
			if (sortOrder == null || sortOrder != "asc")
			{
				searchSorter.sortOrder = -1;
			}
			else
			{
				searchSorter.sortOrder = 1;
			}
			SortedList searchList = new SortedList(m_SearchList, searchSorter);
			m_SearchList = searchList;
		}
		catch (Exception)
		{
		}
	}
}
